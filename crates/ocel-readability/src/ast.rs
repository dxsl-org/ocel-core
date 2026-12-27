// SPDX-License-Identifier: MIT
//! Toolkit-neutral document AST, semantic colour tags, and format detection.

extern crate alloc;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

/// Toolkit-independent RGBA colour carried on parsed document spans.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl DocColor {
    /// Construct an opaque RGB colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Construct an RGBA colour.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Return the colour in little-endian BGRA byte order.
    pub const fn as_bgra_bytes(self) -> [u8; 4] {
        [self.b, self.g, self.r, self.a]
    }
}

/// Semantic text roles stamped on spans by document parsers.
pub mod ink {
    use super::DocColor;

    /// Secondary text: captions, metadata, image placeholders, quotes.
    pub const MUTED: DocColor = DocColor::rgb(166, 173, 200);
    /// Emphasised text: top-level headings, prices, pagination and menu links.
    pub const ACCENT: DocColor = DocColor::rgb(137, 180, 250);
}

/// Semantic syntax-highlighting role tags stamped on code spans.
pub mod code_ink {
    use super::DocColor;

    pub const PLAIN: DocColor = DocColor::rgb(205, 214, 244);
    pub const COMMENT: DocColor = DocColor::rgb(166, 173, 200);
    pub const KEYWORD: DocColor = DocColor::rgb(137, 180, 250);
    pub const STRING: DocColor = DocColor::rgb(166, 227, 161);
    pub const NUMBER: DocColor = DocColor::rgb(250, 179, 135);
    /// Inline code and code blocks without a known language.
    pub const INLINE: DocColor = DocColor::rgb(148, 226, 213);
}

/// Source code languages recognised by format detection and syntax highlighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    C,
    Json,
    Toml,
    Xml,
}

impl Language {
    /// Resolve a language from a fenced code block tag or file extension.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.split_whitespace().next().unwrap_or("") {
            "rust" | "rs" => Some(Self::Rust),
            "c" | "h" | "cpp" | "c++" | "cc" | "cxx" | "hpp" => Some(Self::C),
            "json" | "jsonc" => Some(Self::Json),
            "toml" => Some(Self::Toml),
            "xml" | "svg" | "xsd" | "xsl" => Some(Self::Xml),
            _ => None,
        }
    }

    /// Resolve a language from a URL or file path extension.
    pub fn from_url(url: &str) -> Option<Self> {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let ext = path.rsplit('.').next()?.to_ascii_lowercase();
        Self::from_name(&ext)
    }

    /// Canonical lowercase name of this language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::C => "c",
            Self::Json => "json",
            Self::Toml => "toml",
            Self::Xml => "xml",
        }
    }
}

/// Detected document format.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DocFormat {
    Markdown,
    Html,
    PlainText,
    Source(Language),
    Feed,
}

impl DocFormat {
    /// Auto-detect format from URL path extension and content sniffing.
    pub fn detect_from_url_or_content(url: &str, content: &str) -> Self {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let lower = path.to_ascii_lowercase();
        let trimmed = content.trim_start();

        if lower.ends_with(".rss")
            || lower.ends_with("/rss")
            || lower.ends_with(".atom")
            || lower.ends_with("/feed")
            || ((lower.ends_with(".xml") || trimmed.starts_with("<?xml"))
                && (trimmed.contains("<rss")
                    || trimmed.contains("<feed")
                    || trimmed.contains("<channel")))
        {
            return Self::Feed;
        }

        if let Some(language) = Language::from_url(path) {
            return Self::Source(language);
        }
        if lower.ends_with(".json") || lower.ends_with(".jsonc") {
            return Self::Source(Language::Json);
        }
        if lower.ends_with(".xml") || lower.ends_with(".svg") {
            return Self::Source(Language::Xml);
        }
        if lower.ends_with(".md") || lower.ends_with(".markdown") {
            return Self::Markdown;
        }
        if lower.ends_with(".html") || lower.ends_with(".htm") {
            return Self::Html;
        }
        if lower.ends_with(".txt") || lower.ends_with(".log") {
            return Self::PlainText;
        }

        if ["<!doctype", "<html", "<head", "<body"]
            .iter()
            .any(|prefix| {
                trimmed
                    .as_bytes()
                    .get(..prefix.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
            })
        {
            return Self::Html;
        }

        if trimmed.starts_with("# ") || trimmed.starts_with("## ") || trimmed.contains("\n# ") {
            return Self::Markdown;
        }

        Self::PlainText
    }
}

/// HTML form `<input>` control classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormInputKind {
    Text,
    Password,
    Checkbox,
    Radio,
    Submit,
    Hidden,
    Other,
}

impl FormInputKind {
    /// Parse an HTML `<input type="...">` attribute string.
    pub fn from_type_attr(input_type: &str) -> Self {
        if input_type.eq_ignore_ascii_case("password") {
            Self::Password
        } else if input_type.eq_ignore_ascii_case("checkbox") {
            Self::Checkbox
        } else if input_type.eq_ignore_ascii_case("radio") {
            Self::Radio
        } else if input_type.eq_ignore_ascii_case("submit") {
            Self::Submit
        } else if input_type.eq_ignore_ascii_case("hidden") {
            Self::Hidden
        } else if input_type.is_empty()
            || input_type.eq_ignore_ascii_case("text")
            || input_type.eq_ignore_ascii_case("search")
            || input_type.eq_ignore_ascii_case("email")
            || input_type.eq_ignore_ascii_case("url")
        {
            Self::Text
        } else {
            Self::Other
        }
    }
}

/// Decoded BGRA8888 bitmap returned by an optional [`ImageLoader`].
#[derive(Clone, Debug)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Optional callback invoked by HTML/Markdown parsers to load and decode an image URL.
pub type ImageLoader<'a> = &'a mut dyn FnMut(Option<&str>, &str) -> Option<DecodedImage>;

/// Optional callback invoked by feed/HTML parsers to resolve a relative URL against a base.
pub type UrlResolver<'a> = &'a dyn Fn(&str, &str) -> Option<String>;

/// Inline styled text run produced by document parsers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyledSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// Monospace face only (reader mono): no code backdrop or syntax colour.
    pub mono: bool,
    pub link: Option<String>,
    pub color: Option<DocColor>,
}

impl StyledSpan {
    /// Construct a plain unstyled text span.
    pub fn plain(text: &str) -> Self {
        Self {
            text: String::from(text),
            bold: false,
            italic: false,
            code: false,
            mono: false,
            link: None,
            color: None,
        }
    }

    /// Construct an inline code span tinted with [`code_ink::INLINE`].
    pub fn code(text: &str) -> Self {
        Self {
            text: String::from(text),
            bold: false,
            italic: false,
            code: true,
            mono: false,
            link: None,
            color: Some(code_ink::INLINE),
        }
    }
}

/// Block-level document node produced by HTML, Markdown, Feed, and Readability parsers.
#[derive(Clone, Debug)]
pub enum DocNode {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        spans: Vec<StyledSpan>,
    },
    CodeBlock {
        lang: String,
        lines: Vec<String>,
    },
    ListItem {
        bullet: char,
        indent: u8,
        spans: Vec<StyledSpan>,
    },
    Blockquote {
        lines: Vec<String>,
    },
    Rule,
    RawLines {
        lines: Vec<String>,
    },
    Image {
        width: u32,
        height: u32,
        pixels: Rc<Vec<u8>>,
    },
    DomImage {
        node_id: dom_arena::NodeId,
        width: u32,
        height: u32,
        pixels: Rc<Vec<u8>>,
    },
    LinkedImage {
        width: u32,
        height: u32,
        pixels: Rc<Vec<u8>>,
        link: String,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Button {
        text: String,
        node_id: Option<dom_arena::NodeId>,
    },
    Input {
        input_type: String,
        name: String,
        value: String,
        placeholder: String,
        checked: bool,
        node_id: Option<dom_arena::NodeId>,
    },
}

/// Resolve a relative URL reference against a base URL using a pure-Rust fallback.
pub fn resolve_url_basic(base: &str, reference: &str) -> String {
    let reference = reference.trim();
    if reference.is_empty() {
        return String::from(base);
    }
    if reference.contains("://") {
        return String::from(reference);
    }
    let base = base.split('#').next().unwrap_or(base);
    let Some((scheme, rest)) = base.split_once("://") else {
        return String::from(reference);
    };
    if reference.starts_with("//") {
        return alloc::format!("{scheme}:{reference}");
    }
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let origin = alloc::format!("{scheme}://{}", &rest[..split]);
    if reference.starts_with('/') {
        return alloc::format!("{origin}{reference}");
    }
    let base_path = rest[split..].split('?').next().unwrap_or("/");
    let dir = match base_path.rfind('/') {
        Some(idx) => &base_path[..=idx],
        None => "/",
    };
    alloc::format!("{origin}{dir}{reference}")
}

/// Resolve an HTML `<a href>` hyperlink against `base`, rejecting `javascript:` and
/// empty references.
pub fn resolve_hyperlink(base: &str, reference: &str) -> Option<String> {
    let reference = reference.trim();
    if reference.is_empty() || reference.starts_with("javascript:") {
        return None;
    }
    if reference.starts_with('#') {
        let base_no_hash = base.split('#').next().unwrap_or(base);
        return Some(alloc::format!("{base_no_hash}{reference}"));
    }
    if reference.contains("://") {
        return Some(String::from(reference));
    }
    if reference.starts_with("//") {
        let scheme = base.split("://").next().unwrap_or("https");
        return Some(alloc::format!("{scheme}:{reference}"));
    }
    let (base_scheme, base_rest) = base.split_once("://")?;
    let base_split = base_rest.find(['/', '?']).unwrap_or(base_rest.len());
    let base_authority = &base_rest[..base_split];
    let base_origin = alloc::format!("{base_scheme}://{base_authority}");
    let base_path = &base_rest[base_split..];
    let base_path = base_path.split('?').next().unwrap_or(base_path);
    let joined = if reference.starts_with('/') {
        alloc::format!("{base_origin}{reference}")
    } else if reference.starts_with('?') {
        alloc::format!(
            "{base_origin}{}{reference}",
            if base_path.is_empty() { "/" } else { base_path },
        )
    } else {
        let dir = base_path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        alloc::format!("{base_origin}/{dir}/{reference}")
    };
    Some(joined)
}

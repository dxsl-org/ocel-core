// SPDX-License-Identifier: MIT
//! Colour palettes, semantic ink resolution, typography helpers, and `PixelTarget`
//! drawing primitives for `lipos-html`.

extern crate alloc;
use alloc::string::String;

pub use lipos::render::{Color, PixelTarget};
pub use lipos::surface::fill_rect;
use lipos_text::fonts::{FontId, Fonts};
use ocel_readability::{DocColor, StyledSpan};

/// Convert a toolkit-neutral [`DocColor`] into a packed Lipos BGRA [`Color`].
#[inline]
pub const fn doc_to_color(c: DocColor) -> Color {
    Color::rgba(c.r, c.g, c.b, c.a)
}

/// Convert a Lipos [`Color`] into a toolkit-neutral [`DocColor`].
#[inline]
pub fn color_to_doc(c: Color) -> DocColor {
    DocColor::rgba(c.r(), c.g(), c.b(), c.a())
}

/// Reader / document colour palette used for tinting semantic text and syntax tokens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReaderPalette {
    #[default]
    Dark,
    Light,
    Paper,
}

impl ReaderPalette {
    /// Link foreground colour for this reader palette.
    pub const fn link_color(self) -> Color {
        match self {
            Self::Dark => Color::rgb(137, 180, 250),
            Self::Light => Color::rgb(9, 105, 218),
            Self::Paper => Color::rgb(132, 62, 26),
        }
    }

    /// Accent colour for headings, badges, and emphasised spans.
    pub const fn accent_color(self) -> Color {
        match self {
            Self::Dark => Color::rgb(137, 180, 250),
            Self::Light => Color::rgb(37, 99, 235),
            Self::Paper => Color::rgb(140, 60, 30),
        }
    }

    /// Secondary/muted text colour for captions, metadata, and image placeholders.
    pub const fn muted_color(self) -> Color {
        match self {
            Self::Dark => Color::rgb(166, 173, 200),
            Self::Light => Color::rgb(87, 96, 106),
            Self::Paper => Color::rgb(95, 90, 80),
        }
    }
}

/// Semantic text role resolution against a [`ReaderPalette`].
pub mod ink {
    use super::{doc_to_color, Color, ReaderPalette};

    /// Secondary text role tag.
    pub const MUTED: Color = doc_to_color(ocel_readability::ink::MUTED);
    /// Emphasised text role tag.
    pub const ACCENT: Color = doc_to_color(ocel_readability::ink::ACCENT);

    /// Map a semantic role tag onto the active `palette`; concrete colours pass through.
    pub fn resolve(palette: ReaderPalette, c: Color) -> Color {
        if c == ACCENT {
            palette.accent_color()
        } else if c == MUTED {
            palette.muted_color()
        } else {
            c
        }
    }
}

/// Syntax-highlighting roles and per-palette colours (every token keeps >= 4.5:1 WCAG AA
/// contrast against its code surface).
pub mod code_ink {
    use super::{doc_to_color, Color, ReaderPalette};

    /// Code surface and token colours for one document palette.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct CodePalette {
        pub surface: Color,
        pub plain: Color,
        pub comment: Color,
        pub keyword: Color,
        pub string: Color,
        pub number: Color,
        pub inline: Color,
    }

    pub const DARK: CodePalette = CodePalette {
        surface: Color::rgb(49, 50, 68),
        plain: Color::rgb(205, 214, 244),
        comment: Color::rgb(166, 173, 200),
        keyword: Color::rgb(137, 180, 250),
        string: Color::rgb(166, 227, 161),
        number: Color::rgb(250, 179, 135),
        inline: Color::rgb(148, 226, 213),
    };

    pub const LIGHT: CodePalette = CodePalette {
        surface: Color::rgb(238, 240, 244),
        plain: Color::rgb(36, 41, 47),
        comment: Color::rgb(87, 96, 106),
        keyword: Color::rgb(111, 66, 193),
        string: Color::rgb(17, 99, 41),
        number: Color::rgb(5, 80, 174),
        inline: Color::rgb(149, 56, 0),
    };

    pub const PAPER: CodePalette = CodePalette {
        surface: Color::rgb(233, 229, 218),
        plain: Color::rgb(43, 43, 42),
        comment: Color::rgb(95, 90, 80),
        keyword: Color::rgb(140, 60, 30),
        string: Color::rgb(61, 95, 30),
        number: Color::rgb(30, 80, 130),
        inline: Color::rgb(122, 74, 18),
    };

    pub const PLAIN: Color = doc_to_color(ocel_readability::code_ink::PLAIN);
    pub const COMMENT: Color = doc_to_color(ocel_readability::code_ink::COMMENT);
    pub const KEYWORD: Color = doc_to_color(ocel_readability::code_ink::KEYWORD);
    pub const STRING: Color = doc_to_color(ocel_readability::code_ink::STRING);
    pub const NUMBER: Color = doc_to_color(ocel_readability::code_ink::NUMBER);
    pub const INLINE: Color = doc_to_color(ocel_readability::code_ink::INLINE);

    impl CodePalette {
        /// Select the code palette matching `palette`.
        pub const fn for_palette(palette: ReaderPalette) -> &'static Self {
            match palette {
                ReaderPalette::Dark => &DARK,
                ReaderPalette::Paper => &PAPER,
                ReaderPalette::Light => &LIGHT,
            }
        }

        /// Resolve a semantic code-token role tag onto this palette.
        pub fn resolve(&self, c: Color) -> Color {
            if c == PLAIN {
                self.plain
            } else if c == COMMENT {
                self.comment
            } else if c == KEYWORD {
                self.keyword
            } else if c == STRING {
                self.string
            } else if c == NUMBER {
                self.number
            } else if c == INLINE {
                self.inline
            } else {
                c
            }
        }
    }
}

pub use code_ink::CodePalette;

/// Default light user-agent colours for HTML form controls painted on the web canvas.
pub struct UaLight;

impl UaLight {
    pub const fn input_bg() -> Color {
        Color::rgb(255, 255, 255)
    }
    pub const fn input_focused_border() -> Color {
        Color::rgb(37, 99, 235)
    }
    pub const fn check_color() -> Color {
        Color::rgb(37, 99, 235)
    }
    pub const fn text_primary() -> Color {
        Color::rgb(24, 24, 27)
    }
}

/// Choose the Lipos [`FontId`] face matching a [`StyledSpan`]'s weight, slant, and monospace flags.
pub fn span_face(span: &StyledSpan) -> FontId {
    if span.code || span.mono {
        if span.bold {
            FontId::MONO_BOLD
        } else {
            FontId::MONO
        }
    } else {
        match (span.bold, span.italic) {
            (false, false) => FontId::UI,
            (true, false) => FontId::UI_SEMIBOLD,
            (false, true) => FontId::UI_ITALIC,
            (true, true) => FontId::UI_SEMIBOLD_ITALIC,
        }
    }
}

/// Normalize Unicode and fold case for find-in-page matching (Vietnamese-safe).
pub fn fold_text(text: &str) -> String {
    lipos_text::typography::normalized_chars(text)
        .flat_map(char::to_lowercase)
        .collect()
}

/// Draw text directly onto a [`PixelTarget`] clipped to `clip`, returning its advance width.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    fonts: &Fonts,
    surf: &mut dyn PixelTarget,
    x: f32,
    y: f32,
    text: &str,
    font: FontId,
    px: f32,
    color: Color,
    clip: (i32, i32, i32, i32),
) -> f32 {
    let run = fonts.shape(text, font, px);
    let (width, height) = surf.size();
    let stride = surf.stride();
    fonts.draw_run(
        surf.pixels_mut(),
        (width, height, stride),
        (x, y),
        &run,
        color.as_bgra_bytes(),
        clip,
    );
    run.width
}

/// Nearest-neighbour alpha-blended BGRA image blit onto a [`PixelTarget`] clipped to `clip`.
#[allow(clippy::too_many_arguments)]
pub fn draw_image_clipped(
    surf: &mut dyn PixelTarget,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    pixels: &[u8],
    src_stride: usize,
    source_height: u32,
    clip: (i32, i32, i32, i32),
) {
    if w == 0 || h == 0 || src_stride < 4 || source_height == 0 {
        return;
    }
    let (sw, sh) = surf.size();
    let sw = sw as i32;
    let sh = sh as i32;
    let dst_stride = surf.stride();
    let dst_pixels = surf.pixels_mut();

    let x0 = x.max(0).max(clip.0);
    let y0 = y.max(0).max(clip.1);
    let x1 = (x + w as i32).min(sw).min(clip.2);
    let y1 = (y + h as i32).min(sh).min(clip.3);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let source_width = src_stride / 4;

    for py in y0..y1 {
        let src_y = ((py - y) as u64 * source_height as u64 / h as u64) as usize;
        let src_row = src_y * src_stride;
        let dst_row = py as usize * dst_stride;

        for px in x0..x1 {
            let src_x = ((px - x) as u64 * source_width as u64 / w as u64) as usize;
            let src_offset = src_row + src_x * 4;
            let dst_offset = dst_row + px as usize * 4;

            if src_offset + 3 < pixels.len() && dst_offset + 3 < dst_pixels.len() {
                let sa = pixels[src_offset + 3] as u32;
                if sa == 255 {
                    dst_pixels[dst_offset..dst_offset + 4]
                        .copy_from_slice(&pixels[src_offset..src_offset + 4]);
                } else if sa > 0 {
                    let inv = 255 - sa;
                    let sb = pixels[src_offset] as u32;
                    let sg = pixels[src_offset + 1] as u32;
                    let sr = pixels[src_offset + 2] as u32;

                    let db = dst_pixels[dst_offset] as u32;
                    let dg = dst_pixels[dst_offset + 1] as u32;
                    let dr = dst_pixels[dst_offset + 2] as u32;

                    dst_pixels[dst_offset] = ((sb * sa + db * inv) / 255) as u8;
                    dst_pixels[dst_offset + 1] = ((sg * sa + dg * inv) / 255) as u8;
                    dst_pixels[dst_offset + 2] = ((sr * sa + dr * inv) / 255) as u8;
                    dst_pixels[dst_offset + 3] = 255;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::code_ink::{CodePalette, DARK, LIGHT, PAPER};
    use super::Color;

    fn luminance(c: Color) -> f64 {
        let channel = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn every_code_token_keeps_wcag_aa_contrast_on_its_surface() {
        let palettes: [(&str, CodePalette); 3] =
            [("Dark", DARK), ("Light", LIGHT), ("Paper", PAPER)];
        for (name, p) in palettes {
            for (role, ink) in [
                ("plain", p.plain),
                ("comment", p.comment),
                ("keyword", p.keyword),
                ("string", p.string),
                ("number", p.number),
                ("inline", p.inline),
            ] {
                let ratio = contrast(ink, p.surface);
                assert!(
                    ratio >= 4.5,
                    "{name} {role} contrast {ratio:.2}:1 is below 4.5:1"
                );
            }
        }
    }
}

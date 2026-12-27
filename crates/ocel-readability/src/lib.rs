// SPDX-License-Identifier: MIT
//! Pure Safe-Rust `#![no_std]` HTML/Markdown/Feed parser and Readability article
//! extractor built on [`dom_arena`].

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(test)]
extern crate std;

pub mod ast;
pub mod budget;
pub mod feed;
pub mod html;
pub mod markdown;
pub mod readability;

pub use ast::{
    code_ink, ink, DecodedImage, DocColor, DocFormat, DocNode, FormInputKind, ImageLoader,
    Language, StyledSpan, UrlResolver,
};
pub use dom_arena;
pub use html::{HtmlOutput, ScriptSource};
pub use readability::{extract_article, extract_article_cached, ArticleExtract};

use alloc::string::String;
use alloc::vec::Vec;

/// Parsed document nodes, discovered scripts, and the DOM arena for HTML documents.
pub type ParsedContent = (
    Vec<DocNode>,
    Vec<ScriptSource>,
    Option<dom_arena::DocumentArena>,
);

/// Parse `content` according to `format` with no base URL or external asset loader.
pub fn parse_content(format: DocFormat, content: &str) -> ParsedContent {
    parse_content_with_base(format, content, None)
}

/// Parse `content` according to `format` with an optional `base_url`.
pub fn parse_content_with_base(
    format: DocFormat,
    content: &str,
    base_url: Option<&str>,
) -> ParsedContent {
    parse_content_with_loader(format, content, base_url, None, None)
}

/// Parse `content` according to `format` with optional image loader and URL resolver callbacks.
pub fn parse_content_with_loader(
    format: DocFormat,
    content: &str,
    base_url: Option<&str>,
    loader: Option<ImageLoader<'_>>,
    resolver: Option<UrlResolver<'_>>,
) -> ParsedContent {
    match format {
        DocFormat::Markdown => (
            markdown::parse_markdown_with_loader(content, base_url, loader),
            Vec::new(),
            None,
        ),
        DocFormat::Html => {
            let res = html::parse_html_with_loader(content, base_url, loader);
            (res.nodes, res.scripts, Some(res.arena))
        }
        DocFormat::Feed => (
            feed::parse_feed_to_nodes_with_resolver(content, base_url, resolver),
            Vec::new(),
            None,
        ),
        DocFormat::Source(language) => (
            alloc::vec![DocNode::CodeBlock {
                lang: String::from(language.name()),
                lines: content.lines().map(String::from).collect(),
            }],
            Vec::new(),
            None,
        ),
        DocFormat::PlainText => {
            let mut lines = Vec::new();
            for l in content.lines() {
                lines.push(String::from(l));
            }
            (alloc::vec![DocNode::RawLines { lines }], Vec::new(), None)
        }
    }
}

/// Budget-checked counterpart to [`parse_content_with_base`].
pub fn parse_content_with_base_checked(
    format: DocFormat,
    content: &str,
    base_url: Option<&str>,
) -> Result<ParsedContent, String> {
    parse_content_with_loader_checked(format, content, base_url, None, None)
}

/// Budget-checked counterpart to [`parse_content_with_loader`].
pub fn parse_content_with_loader_checked(
    format: DocFormat,
    content: &str,
    base_url: Option<&str>,
    loader: Option<ImageLoader<'_>>,
    resolver: Option<UrlResolver<'_>>,
) -> Result<ParsedContent, String> {
    budget::validate_text(content)?;
    if matches!(format, DocFormat::Html) {
        let output = html::parse_html_with_loader_checked(content, base_url, loader)?;
        return Ok((output.nodes, output.scripts, Some(output.arena)));
    }
    if matches!(format, DocFormat::Feed) {
        return Ok((
            feed::parse_feed_to_nodes_with_resolver(content, base_url, resolver),
            Vec::new(),
            None,
        ));
    }
    if content.lines().count() > budget::MAX_DOM_NODES {
        return Err(String::from("Document exceeds node/line budget"));
    }
    if matches!(format, DocFormat::Markdown) {
        budget::validate_markdown(content)?;
    }
    Ok(parse_content_with_loader(
        format, content, base_url, loader, resolver,
    ))
}

#[cfg(test)]
mod detection_tests {
    use super::*;

    #[test]
    fn extensionless_html_is_case_insensitive() {
        for prefix in [
            "<!doctype html>",
            "<!DOCTYPE HTML>",
            "<HtMl>",
            "<HEAD>",
            "<BoDy>",
        ] {
            let content = alloc::format!(" \n{prefix}<p>Example Domain</p>");
            assert_eq!(
                DocFormat::detect_from_url_or_content("http://example.com/", &content),
                DocFormat::Html
            );
        }
        assert_eq!(
            DocFormat::detect_from_url_or_content("file:///source.txt", "<!doctype html>"),
            DocFormat::PlainText
        );
        assert_eq!(
            DocFormat::detect_from_url_or_content("file:///app.json", "{}"),
            DocFormat::Source(Language::Json)
        );
        assert_eq!(
            DocFormat::detect_from_url_or_content("file:///tsconfig.jsonc", "{ /* comment */ }"),
            DocFormat::Source(Language::Json)
        );
        assert_eq!(
            DocFormat::detect_from_url_or_content("file:///manifest.xml", "<manifest></manifest>"),
            DocFormat::Source(Language::Xml)
        );
        assert_eq!(
            DocFormat::detect_from_url_or_content("https://news.ycombinator.com/rss", ""),
            DocFormat::Feed
        );
        assert_eq!(
            DocFormat::detect_from_url_or_content("https://blog.test/feed.atom", ""),
            DocFormat::Feed
        );
        assert_eq!(
            DocFormat::detect_from_url_or_content(
                "https://news.test/feed.xml",
                "<rss version='2.0'><channel><title>News</title></channel></rss>"
            ),
            DocFormat::Feed
        );
    }

    #[test]
    fn test_rss_and_atom_feed_parsing() {
        let rss_xml = r#"
            <rss version="2.0">
                <channel>
                    <title>CellOS Engineering Feed</title>
                    <description>Updates from the microkernel development team</description>
                    <link>https://cellos.org</link>
                    <item>
                        <title>Announcing CellOS G2 Architecture</title>
                        <link>https://cellos.org/posts/g2-launch</link>
                        <pubDate>Mon, 19 Oct 2026 09:00:00 GMT</pubDate>
                        <description>Formal memory isolation combined with single address space performance.</description>
                    </item>
                    <item>
                        <title>Universal Reader Engine Released</title>
                        <link>https://cellos.org/posts/reader-engine</link>
                        <pubDate>Sun, 18 Oct 2026 15:30:00 GMT</pubDate>
                        <description>Ocel gains Bionic Reading, RSS feed parsing and multi-page stitching.</description>
                    </item>
                </channel>
            </rss>
        "#;
        let nodes = feed::parse_feed_to_nodes(rss_xml, Some("https://cellos.org/"));
        assert!(nodes.iter().any(|n| matches!(n, DocNode::Heading { text, .. } if text.contains("CellOS Engineering Feed"))));
        assert!(nodes.iter().any(|n| matches!(n, DocNode::ListItem { spans, .. } if spans.iter().any(|s| s.text == "Announcing CellOS G2 Architecture" && s.link.as_deref() == Some("https://cellos.org/posts/g2-launch")))));
        assert!(nodes.iter().any(|n| matches!(n, DocNode::ListItem { spans, .. } if spans.iter().any(|s| s.text == "Universal Reader Engine Released"))));
        assert!(nodes.iter().any(|n| match n {
            DocNode::Paragraph { spans } => spans
                .iter()
                .any(|s| s.text.contains("Formal memory isolation")),
            _ => false,
        }));

        let atom_xml = r#"
            <feed xmlns="http://www.w3.org/2005/Atom">
                <title>Hacker News Atom</title>
                <subtitle>Technology news feed</subtitle>
                <entry>
                    <title>Show HN: Ocel Fast Reader</title>
                    <link href="https://news.ycombinator.com/item?id=99999" />
                    <published>2026-10-19T10:00:00Z</published>
                    <summary>A native lightweight document and feed viewer.</summary>
                </entry>
            </feed>
        "#;
        let atom_nodes = feed::parse_feed_to_nodes(atom_xml, None);
        assert!(atom_nodes.iter().any(
            |n| matches!(n, DocNode::Heading { text, .. } if text.contains("Hacker News Atom"))
        ));
        assert!(atom_nodes.iter().any(|n| matches!(n, DocNode::ListItem { spans, .. } if spans.iter().any(|s| s.text == "Show HN: Ocel Fast Reader" && s.link.as_deref() == Some("https://news.ycombinator.com/item?id=99999")))));
    }
}

// SPDX-License-Identifier: MIT
//! Markdown parser producing toolkit-neutral [`DocNode`] elements.

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{ink, DocNode, ImageLoader, StyledSpan};

/// Parse Markdown with no base URL or image loader.
pub fn parse_markdown(input: &str) -> Vec<DocNode> {
    parse_markdown_with_loader(input, None, None)
}

/// Parse Markdown with an optional base URL and no image loader.
pub fn parse_markdown_with_base(input: &str, base_url: Option<&str>) -> Vec<DocNode> {
    parse_markdown_with_loader(input, base_url, None)
}

/// Parse Markdown with an optional base URL and image decoder callback.
pub fn parse_markdown_with_loader(
    input: &str,
    base_url: Option<&str>,
    mut loader: Option<ImageLoader<'_>>,
) -> Vec<DocNode> {
    let mut nodes = Vec::new();
    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_lines = Vec::new();

    let mut in_table = false;
    let mut table_headers: Vec<String> = Vec::new();
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    for line in input.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("```") {
            if in_code_block {
                nodes.push(DocNode::CodeBlock {
                    lang: core::mem::take(&mut code_lang),
                    lines: core::mem::take(&mut code_lines),
                });
                in_code_block = false;
            } else {
                in_code_block = true;
                code_lang = String::from(trimmed.trim_start_matches("```").trim());
            }
            continue;
        }

        if in_code_block {
            code_lines.push(String::from(line));
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.len() > 1 {
            let cells = split_table_cells(trimmed);
            if !in_table {
                table_headers = cells;
                in_table = true;
            } else {
                let is_separator = cells.iter().all(|c| {
                    c.chars()
                        .all(|ch| ch == '-' || ch == ':' || ch.is_whitespace())
                });
                if !is_separator {
                    table_rows.push(cells);
                }
            }
            continue;
        } else if in_table {
            nodes.push(DocNode::Table {
                headers: core::mem::take(&mut table_headers),
                rows: core::mem::take(&mut table_rows),
            });
            in_table = false;
        }

        if trimmed.is_empty() {
            continue;
        }

        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            nodes.push(DocNode::Rule);
            continue;
        }

        if trimmed.starts_with("![") {
            if let Some(close_bracket) = trimmed.find("](") {
                if trimmed.ends_with(')') {
                    let alt = &trimmed[2..close_bracket];
                    let url = &trimmed[close_bracket + 2..trimmed.len() - 1];
                    let mut loaded = false;
                    if let Some(load) = loader.as_deref_mut() {
                        if let Some(img) = load(base_url, url) {
                            nodes.push(DocNode::Image {
                                width: img.width,
                                height: img.height,
                                pixels: alloc::rc::Rc::new(img.pixels),
                            });
                            loaded = true;
                        }
                    }
                    if !loaded {
                        let mut span = StyledSpan::plain(&alloc::format!(
                            "[🖼 {}]",
                            if alt.is_empty() { "Image" } else { alt }
                        ));
                        span.color = Some(ink::MUTED);
                        nodes.push(DocNode::Paragraph {
                            spans: alloc::vec![span],
                        });
                    }
                    continue;
                }
            }
        }

        if let Some(rest) = trimmed.strip_prefix("# ") {
            nodes.push(DocNode::Heading {
                level: 1,
                text: String::from(rest.trim()),
            });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            nodes.push(DocNode::Heading {
                level: 2,
                text: String::from(rest.trim()),
            });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            nodes.push(DocNode::Heading {
                level: 3,
                text: String::from(rest.trim()),
            });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("#### ") {
            nodes.push(DocNode::Heading {
                level: 4,
                text: String::from(rest.trim()),
            });
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("> ") {
            nodes.push(DocNode::Blockquote {
                lines: alloc::vec![String::from(rest)],
            });
            continue;
        }

        let indent = (line.len() - line.trim_start().len()) as u8 / 2;
        if let Some(rest) = trimmed.strip_prefix("- ") {
            nodes.push(DocNode::ListItem {
                bullet: '*',
                indent,
                spans: parse_inlines(rest),
            });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("* ") {
            nodes.push(DocNode::ListItem {
                bullet: '*',
                indent,
                spans: parse_inlines(rest),
            });
            continue;
        }
        let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && (trimmed[digits..].starts_with(". ") || trimmed[digits..].starts_with(") "))
        {
            nodes.push(DocNode::ListItem {
                bullet: '\0',
                indent,
                spans: parse_inlines(trimmed),
            });
            continue;
        }

        nodes.push(DocNode::Paragraph {
            spans: parse_inlines(trimmed),
        });
    }

    if in_table && !table_headers.is_empty() {
        nodes.push(DocNode::Table {
            headers: table_headers,
            rows: table_rows,
        });
    }

    if in_code_block && !code_lines.is_empty() {
        nodes.push(DocNode::CodeBlock {
            lang: code_lang,
            lines: code_lines,
        });
    }

    nodes
}

fn split_table_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
    trimmed.split('|').map(|c| String::from(c.trim())).collect()
}

/// Parse inline markdown: `` `code` ``, `**bold**`, `[link](url)`.
pub fn parse_inlines(text: &str) -> Vec<StyledSpan> {
    let mut spans = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let delimiter = if rest.starts_with("**") {
            Some(("**", 2u8))
        } else if rest.starts_with('`') {
            Some(("`", 1u8))
        } else {
            None
        };
        if let Some((marker, kind)) = delimiter {
            if let Some(end) = rest[marker.len()..].find(marker) {
                if !plain.is_empty() {
                    spans.push(StyledSpan::plain(&plain));
                    plain.clear();
                }
                let end = marker.len() + end;
                let mut span = StyledSpan::plain(&rest[marker.len()..end]);
                span.code = kind == 1;
                span.bold = kind == 2;
                spans.push(span);
                rest = &rest[end + marker.len()..];
                continue;
            }
        }
        if let Some(after) = rest.strip_prefix('[') {
            if let Some(close) = after.find("](") {
                if let Some(end) = after[close + 2..].find(')') {
                    if !plain.is_empty() {
                        spans.push(StyledSpan::plain(&plain));
                        plain.clear();
                    }
                    let mut span = StyledSpan::plain(&after[..close]);
                    span.link = Some(String::from(&after[close + 2..close + 2 + end]));
                    span.color = Some(ink::ACCENT);
                    spans.push(span);
                    rest = &after[close + 3 + end..];
                    continue;
                }
            }
        }
        let c = rest.chars().next().unwrap();
        plain.push(c);
        rest = &rest[c.len_utf8()..];
    }
    if !plain.is_empty() {
        spans.push(StyledSpan::plain(&plain));
    }
    spans
}

# ocel-readability

Pure Safe-Rust `#![no_std]` (`#![forbid(unsafe_code)]`) HTML tokenizer, Markdown/RSS/Atom parser, bounded parser budgets, and Readability article extractor built on [`dom-arena`](https://crates.io/crates/dom-arena).

## Features

- Toolkit-neutral AST (`DocColor`, `StyledSpan`, `DocNode`, `FormInputKind`, `DocFormat`, `Language`).
- HTML5-subset tokenizer & `DocumentArena` builder with optional resource/image loader hooks.
- RSS 2.0 & Atom feed parser and Markdown parser.
- Full Readability article extraction (`extract_article`, `extract_article_cached`) supporting JSON-LD, OpenGraph/meta, semantic HTML5 scoring, and portal/homepage detection.

## License

MIT

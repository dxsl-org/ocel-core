# ocel-core

Pure Safe-Rust `#![no_std]` DOM arena, HTML/Markdown/Feed/Readability document parser, CSS/Taffy layout engine, and Lipos `HtmlView` renderer extracted from the Ocel browser.

## Crates

- **`dom-arena`**: Arena-backed DOM tree (`DocumentArena`, `NodeId`, `NodeData`) and postcard DOM mutation protocol.
- **`ocel-readability`**: Zero-UI `#![no_std]` HTML5-subset tokenizer, Markdown/RSS/Atom parsers, bounded resource budgets, and full Readability article extractor.
- **`lipos-html`**: `#![no_std]` syntax highlighter, CSS cascade/selector engine, Taffy flexbox/grid/block web layout engine, `PixelTarget` painter, and Lipos `HtmlView` widget.

## License

MIT — see [LICENSE](LICENSE).

# lipos-html

Pure Safe-Rust `#![no_std]` (`#![forbid(unsafe_code)]`) CSS cascade, Taffy flexbox/grid/block web layout engine, syntax highlighter, `PixelTarget` painter, and Lipos [`HtmlView`] widget built on [`dom-arena`](https://crates.io/crates/dom-arena), [`ocel-readability`](https://crates.io/crates/ocel-readability), and [`lipos`](https://crates.io/crates/lipos).

## Features

- `syntax`: zero-runtime lexical syntax highlighter (`Highlighter`, `Language`) for Rust, C/C++, JSON, TOML, and XML.
- `css`: CSS selector matching, cascade, and Taffy style computation (`Stylesheet`, `ComputedStyle`).
- `web`: Taffy-backed HTML layout engine (`WebLayout`), text wrapping, search, link hit-testing, and `PixelTarget` rendering (`paint_lines`, `paint_lines_themed`, `WebLayout::paint`).
- `widget`: retained Lipos `Node` widget (`HtmlView`) with reactive HTML updates and link callbacks.

## License

MIT

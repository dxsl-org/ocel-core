// SPDX-License-Identifier: MIT
//! Pure Safe-Rust `#![no_std]` CSS cascade, Taffy web layout engine, syntax highlighter,
//! `PixelTarget` painter, and Lipos [`HtmlView`] widget.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(test)]
extern crate std;

pub mod css;
pub mod palette;
pub mod syntax;
pub mod web;
pub mod widget;

pub use dom_arena;
pub use ocel_readability;
pub use palette::{code_ink, ink, CodePalette, ReaderPalette};
pub use syntax::{Highlighter, Language};
pub use web::{
    paint_lines, paint_lines_themed, run_color, scale_lines, wrap_runs, FormInputLayout, TextLine,
    TextRun, WebLayout,
};
pub use widget::HtmlView;

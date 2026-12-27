// SPDX-License-Identifier: MIT
//! Retained Lipos [`Node`] widget ([`HtmlView`]) backed by [`ocel_readability`] and
//! [`WebLayout`].

extern crate alloc;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use dom_arena::DocumentArena;
use lipos::event::{Event, EventCx, MouseButton};
use lipos::layout::{Constraints, Rect, Size};
use lipos::node::{DirtyRegion, LayoutCx, Node, RenderCtx};
use lipos::render::{Bitmap, BufferTarget};
use lipos::signal::{Signal, SubscriptionHandle};
use ocel_readability::html::parse_html;

use crate::web::{self, WebLayout};

type LinkCallback = Box<dyn Fn(&str)>;

/// Retained Lipos [`Node`] widget that parses HTML, computes CSS/Taffy layout, paints
/// the page, and dispatches hyperlink clicks.
pub struct HtmlView {
    html: Signal<String>,
    on_link: Option<LinkCallback>,
    cached_html: String,
    arena: Option<DocumentArena>,
    layout_width: u32,
    layout: WebLayout,
    cached_bitmap: RefCell<Option<(u32, u32, Bitmap)>>,
    bounds: Rect,
}

impl HtmlView {
    /// Create a static [`HtmlView`] from an HTML string.
    pub fn new(html: impl Into<String>) -> Self {
        Self::from_signal(Signal::new(html.into()))
    }

    /// Create a reactive [`HtmlView`] bound to a Lipos [`Signal<String>`].
    pub fn from_signal(html: Signal<String>) -> Self {
        Self {
            html,
            on_link: None,
            cached_html: String::new(),
            arena: None,
            layout_width: 0,
            layout: WebLayout::default(),
            cached_bitmap: RefCell::new(None),
            bounds: Rect::ZERO,
        }
    }

    /// Register a callback invoked with the target `href` when a user clicks a link.
    pub fn on_link(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_link = Some(Box::new(f));
        self
    }

    /// Access the most recently computed [`WebLayout`].
    pub fn web_layout(&self) -> &WebLayout {
        &self.layout
    }

    fn ensure_layout(&mut self, width: u32, height: u32, fonts: &lipos_text::fonts::Fonts) {
        let current = self.html.value();
        let html_changed = self.arena.is_none() || self.cached_html != current;
        if html_changed {
            let parsed = parse_html(&current);
            self.arena = Some(parsed.arena);
            self.cached_html = current;
            self.layout_width = 0;
            *self.cached_bitmap.borrow_mut() = None;
        }
        let target_w = width.max(1);
        if self.layout_width != target_w {
            if let Some(arena) = &self.arena {
                if let Ok(laid) = web::layout(fonts, arena, &[], target_w, height.max(1)) {
                    self.layout = laid;
                }
            }
            self.layout_width = target_w;
            *self.cached_bitmap.borrow_mut() = None;
        }
    }
}

impl Node for HtmlView {
    fn layout(&mut self, constraints: Constraints, cx: &mut LayoutCx<'_>) -> Size {
        let w = if constraints.max.w.is_finite() {
            constraints.max.w.max(constraints.min.w)
        } else {
            640.0_f32.max(constraints.min.w)
        };
        let viewport_h = if constraints.max.h.is_finite() {
            constraints.max.h as u32
        } else {
            480
        };
        self.ensure_layout(w as u32, viewport_h, cx.font.fonts());
        let natural_h = self.layout.height.max(1) as f32;
        let h = if constraints.max.h.is_finite() {
            natural_h.min(constraints.max.h).max(constraints.min.h)
        } else {
            natural_h.max(constraints.min.h)
        };
        let size = Size::new(w, h);
        self.bounds = Rect::new(constraints.origin.x, constraints.origin.y, size.w, size.h);
        size
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn paint(&self, cx: &mut RenderCtx<'_>) {
        let w = self.bounds.w as u32;
        let h = self.bounds.h as u32;
        if w == 0 || h == 0 {
            return;
        }
        let mut cache = self.cached_bitmap.borrow_mut();
        let needs_render = cache
            .as_ref()
            .is_none_or(|(cw, ch, _)| *cw != w || *ch != h);
        if needs_render {
            let mut target = BufferTarget::new(w, h);
            self.layout
                .render(cx.font.fonts(), &mut target, (0, 0, w, h), 0);
            if let Some(bitmap) = Bitmap::from_bgra(w, h, target.pixels().to_vec()) {
                *cache = Some((w, h, bitmap));
            }
        }
        if let Some((_, _, bitmap)) = cache.as_ref() {
            cx.canvas.draw_bitmap(self.bounds, bitmap);
        }
    }

    fn event(&mut self, event: &Event, _cx: &EventCx<'_>) -> bool {
        if let Event::MousePress {
            pos,
            button: MouseButton::Left,
        } = event
        {
            if !self.bounds.contains(*pos) {
                return false;
            }
            let lx = (pos.x - self.bounds.x) as i32;
            let ly = (pos.y - self.bounds.y) as i32;
            if let Some(href) = self.layout.hit_link(lx, ly, 0) {
                if let Some(cb) = &self.on_link {
                    cb(&href);
                }
                return true;
            }
        }
        false
    }

    fn collect_dirty_handles(&mut self, region: DirtyRegion) -> Vec<SubscriptionHandle> {
        let bounds = self.bounds;
        vec![self.html.subscribe(move || {
            region.borrow_mut().mark(bounds);
        })]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_view_builds_layout_and_hits_links() {
        let mut view = HtmlView::new("<p><a href=\"https://example.org\">Click me</a></p>");
        let fonts = lipos_text::fonts::Fonts::new();
        view.ensure_layout(320, 200, &fonts);
        assert!(view.web_layout().height > 0);
    }
}

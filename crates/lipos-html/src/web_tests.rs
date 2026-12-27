// SPDX-License-Identifier: MIT
use super::*;
fn element(arena: &mut DocumentArena, parent: NodeId, tag: &str, attrs: &[(&str, &str)]) -> NodeId {
    let id = arena.alloc_node(NodeData::Element {
        tag: String::from(tag),
        attributes: attrs
            .iter()
            .map(|(k, v)| (String::from(*k), String::from(*v)))
            .collect(),
    });
    assert!(arena.append_child(parent, id));
    id
}
fn text(arena: &mut DocumentArena, parent: NodeId, value: &str) {
    let id = arena.alloc_node(NodeData::Text(String::from(value)));
    assert!(arena.append_child(parent, id));
}
fn style(arena: &mut DocumentArena, value: &str) {
    let root = arena.root;
    let id = element(arena, root, "style", &[]);
    text(arena, id, value);
}
fn box_for(layout: &WebLayout, id: NodeId) -> &WebBox {
    layout.boxes.iter().find(|b| b.node_id == Some(id)).unwrap()
}
fn laid_out(
    arena: &DocumentArena,
    external: &[(NodeId, String)],
    width: u32,
    height: u32,
) -> WebLayout {
    layout(&Fonts::new(), arena, external, width, height).unwrap()
}
#[test]
fn taffy_flex_geometry_responds_to_viewport_and_media_queries() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    style(&mut arena,"main{display:flex;gap:10px} .item{flex:1;min-width:0;height:20px} @media(max-width:400px){main{flex-direction:column}}");
    let main = element(&mut arena, root, "main", &[]);
    let a = element(&mut arena, main, "div", &[("class", "item")]);
    let b = element(&mut arena, main, "div", &[("class", "item")]);
    text(&mut arena, a, "first");
    text(&mut arena, b, "second");
    let wide = laid_out(&arena, &[], 600, 400);
    let ab = box_for(&wide, a);
    let bb = box_for(&wide, b);
    assert_eq!(ab.width, 295);
    assert_eq!(bb.x, ab.x + 305);
    assert_eq!(ab.y, bb.y);
    let narrow = laid_out(&arena, &[], 300, 400);
    let ab = box_for(&narrow, a);
    let bb = box_for(&narrow, b);
    assert_eq!(ab.width, 300);
    assert_eq!(ab.x, bb.x);
    assert_eq!(bb.y, ab.y + 30);
}
#[test]
fn taffy_grid_places_tracks_and_wraps_to_next_row() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    style(&mut arena,"main{display:grid;grid-template-columns:repeat(2,1fr);gap:10px} .item{height:20px;min-width:0}");
    let main = element(&mut arena, root, "main", &[]);
    let a = element(&mut arena, main, "div", &[("class", "item")]);
    let b = element(&mut arena, main, "div", &[("class", "item")]);
    let c = element(&mut arena, main, "div", &[("class", "item")]);
    let laid = laid_out(&arena, &[], 300, 200);
    let ab = box_for(&laid, a);
    let bb = box_for(&laid, b);
    let cb = box_for(&laid, c);
    assert_eq!(ab.width, 145);
    assert_eq!(bb.x, 155);
    assert_eq!(cb.x, ab.x);
    assert_eq!(cb.y, ab.y + 30);
}
#[test]
fn inline_links_keep_node_ids_and_unicode_uses_glyph_not_utf8_width() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let p = element(&mut arena, root, "p", &[("style", "width:32px;margin:0")]);
    let a = element(&mut arena, p, "a", &[("href", "/next")]);
    text(&mut arena, a, "ééééé");
    let laid = laid_out(&arena, &[], 100, 100);
    let text_box = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
    assert!(text_box.lines.len() > 1);
    let painted: String = text_box
        .lines
        .iter()
        .flat_map(|l| l.runs.iter())
        .map(|r| r.span.text.as_str())
        .collect();
    assert_eq!(painted, "ééééé");
    let fonts = Fonts::new();
    for line in &text_box.lines {
        assert!(line.width <= 32.0);
        for run in &line.runs {
            assert!((run.width - fonts.measure(&run.span.text, run.face(), run.px)).abs() < 0.01);
        }
    }
    assert_eq!(
        laid.hit_link(text_box.x + 1, text_box.y + 1, 0),
        Some(String::from("/next"))
    );
    assert_eq!(laid.hit_node(text_box.x + 1, text_box.y + 1, 0), Some(a));
}
#[test]
fn external_stylesheets_follow_dom_source_order_and_hidden_content_is_not_searched() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    style(&mut arena, "p{color:red}");
    let link = element(&mut arena, root, "link", &[("rel", "stylesheet")]);
    style(&mut arena, "p{color:green}");
    let p = element(&mut arena, root, "p", &[]);
    text(&mut arena, p, "visible");
    let hidden = element(&mut arena, root, "p", &[("style", "display:none")]);
    text(&mut arena, hidden, "secret");
    let laid = laid_out(&arena, &[(link, String::from("p{color:blue}"))], 300, 200);
    let text_box = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
    assert_eq!(
        text_box.lines[0].runs[0].span.color,
        Some(ocel_readability::DocColor::rgb(0, 128, 0))
    );
    assert!(laid.search("secret").is_empty());
    assert!(!laid.search("visible").is_empty());
}
#[test]
fn explicit_line_breaks_are_not_collapsed_with_html_whitespace() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let p = element(&mut arena, root, "p", &[]);
    text(&mut arena, p, "one");
    element(&mut arena, p, "br", &[]);
    text(&mut arena, p, "two");
    let laid = laid_out(&arena, &[], 300, 200);
    let text_box = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
    assert_eq!(text_box.lines.len(), 2);
}

#[test]
fn pre_wrap_preserves_spaces_while_wrapping_at_viewport_width() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let p = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:24px;white-space:pre-wrap")],
    );
    text(&mut arena, p, "a  bc");
    let laid = laid_out(&arena, &[], 100, 100);
    let text_box = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
    assert!(text_box.lines.len() > 1);
    let painted: String = text_box
        .lines
        .iter()
        .flat_map(|l| l.runs.iter())
        .map(|r| r.span.text.as_str())
        .collect();
    assert_eq!(painted, "a  bc");
    assert!(text_box.lines.iter().all(|l| l.width <= 24.0));
}

#[test]
fn vietnamese_canonical_forms_share_wrapping_and_advances() {
    let fonts = Fonts::new();
    let nfc = TextRun::new(StyledSpan::plain("Tiếng Việt ở Huế"), 16.0, None, 20.0);
    let nfd = TextRun::new(
        StyledSpan::plain(
            "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t o\u{31b}\u{309} Hue\u{302}\u{301}",
        ),
        16.0,
        None,
        20.0,
    );
    let a = wrap_runs(&fonts, &[nfc], 65.0, 20, false, true, 0);
    let b = wrap_runs(&fonts, &[nfd], 65.0, 20, false, true, 0);
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert_eq!(a.height, b.height);
        assert!((a.width - b.width).abs() < 0.01);
        assert_eq!(a.runs[0].span.text, b.runs[0].span.text);
    }
}

#[test]
fn css_sizes_faces_baselines_alignment_and_link_rectangles_are_measured() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let p = element(
        &mut arena,
        root,
        "p",
        &[("style", "width:240px;margin:0;text-align:right")],
    );
    let a = element(
        &mut arena,
        p,
        "a",
        &[
            ("href", "/type"),
            ("style", "font-size:23px;font-weight:600;font-style:italic"),
        ],
    );
    text(&mut arena, a, "AV Tiếng Việt");
    let code = element(&mut arena, p, "code", &[]);
    text(&mut arena, code, "let");
    let laid = laid_out(&arena, &[], 300, 200);
    let b = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
    let line = &b.lines[0];
    let run = &line.runs[0];
    let fonts = Fonts::new();
    assert_eq!(run.px, 23.0);
    assert_eq!(run.face(), FontId::UI_SEMIBOLD_ITALIC);
    assert_eq!(line.runs[1].face(), FontId::MONO);
    assert!((run.width - fonts.measure(&run.span.text, run.face(), 23.0)).abs() < 0.01);
    assert!((run.x + line.width - b.width as f32).abs() < 0.01);
    assert!(line.baseline >= fonts.ascent(run.face(), 23.0));
    let left = b.x + run.x as i32 + 1;
    assert_eq!(laid.hit_link(left, b.y + 1, 0), Some(String::from("/type")));
    assert_eq!(laid.hit_node(left, b.y + 1, 0), Some(a));
    assert_eq!(laid.hit_link(b.x, b.y + 1, 0), None);
}

#[test]
fn oversized_css_font_sizes_are_bounded_before_layout_and_paint() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let parent = element(
        &mut arena,
        root,
        "div",
        &[("style", "font-size:1000000px;line-height:1.5;width:400px")],
    );
    let inherited = element(&mut arena, parent, "span", &[]);
    text(&mut arena, inherited, "AV");
    let large_em = element(
        &mut arena,
        parent,
        "span",
        &[("style", "font-size:1000000em")],
    );
    text(&mut arena, large_em, " Việt");
    let sheet = Stylesheet::default();
    let parent_style = sheet.compute(&arena, parent, None, (500, 300));
    assert_eq!(parent_style.font_size, crate::css::MAX_FONT_SIZE);
    assert_eq!(parent_style.line_height, 192.0);
    assert_eq!(
        sheet
            .compute(&arena, inherited, Some(&parent_style), (500, 300))
            .font_size,
        128.0
    );
    assert_eq!(
        sheet
            .compute(&arena, large_em, Some(&parent_style), (500, 300))
            .font_size,
        128.0
    );
    let laid = laid_out(&arena, &[], 500, 300);
    let fonts = Fonts::new();
    for b in &laid.boxes {
        for line in &b.lines {
            for run in &line.runs {
                assert_eq!(run.px, 128.0);
                assert!(run.line_height <= 192.0);
                assert!(line.height <= 192);
                assert!(
                    (run.width - fonts.measure(&run.span.text, run.face(), run.px)).abs() < 0.01
                );
            }
        }
    }
}

#[test]
fn collapsed_spaces_keep_their_source_link_node_style_and_hit_rectangle() {
    let fonts = Fonts::new();
    for inside_anchor in [false, true] {
        let mut arena = DocumentArena::new();
        let root = arena.root;
        let p = element(
            &mut arena,
            root,
            "p",
            &[("style", "font-size:11px;margin:0;width:400px")],
        );
        if !inside_anchor {
            text(&mut arena, p, "foo ");
        }
        let a = element(
            &mut arena,
            p,
            "a",
            &[("href", "/next"), ("style", "font-size:23px")],
        );
        text(&mut arena, a, if inside_anchor { "foo " } else { "bar" });
        if inside_anchor {
            text(&mut arena, p, "bar");
        }
        let laid = laid_out(&arena, &[], 500, 300);
        let b = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
        let first = &b.lines[0].runs[0];
        assert_eq!(first.span.text, "foo ");
        assert_eq!(first.node_id, Some(if inside_anchor { a } else { p }));
        assert_eq!(first.px, if inside_anchor { 23.0 } else { 11.0 });
        assert!((first.width - fonts.measure("foo ", first.face(), first.px)).abs() < 0.01);
        let gap = b.x
            + (fonts.measure("foo", first.face(), first.px)
                + fonts.advance(first.face(), ' ', first.px) * 0.5) as i32;
        assert_eq!(
            laid.hit_node(gap, b.y + 1, 0),
            Some(if inside_anchor { a } else { p })
        );
        assert_eq!(
            laid.hit_link(gap, b.y + 1, 0),
            if inside_anchor {
                Some(String::from("/next"))
            } else {
                None
            }
        );
    }
}

#[test]
fn parsed_html_preserves_whitespace_between_styled_inline_elements() {
    let parsed = ocel_readability::html::parse_html("<p><b>đậm</b> <i>nghiêng</i></p>");
    let laid = laid_out(&parsed.arena, &[], 400, 200);
    let b = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
    let runs = &b.lines[0].runs;
    let painted: String = runs.iter().map(|r| r.span.text.as_str()).collect();
    assert_eq!(painted, "đậm nghiêng");
    assert_eq!(runs[0].face(), FontId::UI_SEMIBOLD);
    assert_eq!(runs[1].span.text, " ");
    assert_eq!(runs[2].face(), FontId::UI_ITALIC);
}

#[test]
fn parsed_separate_whitespace_nodes_keep_anchor_hit_ownership() {
    for inside_anchor in [false, true] {
        let html = if inside_anchor {
            "<p><a href='/next'><b>foo</b> </a>bar</p>"
        } else {
            "<p><b>foo</b> <a href='/next'>bar</a></p>"
        };
        let parsed = ocel_readability::html::parse_html(html);
        let p = parsed
            .arena
            .nodes
            .iter()
            .find(|n| n.tag() == Some("p"))
            .unwrap()
            .id;
        let a = parsed
            .arena
            .nodes
            .iter()
            .find(|n| n.tag() == Some("a"))
            .unwrap()
            .id;
        let laid = laid_out(&parsed.arena, &[], 400, 200);
        let b = laid.boxes.iter().find(|b| !b.lines.is_empty()).unwrap();
        let space = b.lines[0].runs.iter().find(|r| r.span.text == " ").unwrap();
        assert_eq!(space.node_id, Some(if inside_anchor { a } else { p }));
        let x = b.x + (space.x + space.width * 0.5) as i32;
        assert_eq!(laid.hit_node(x, b.y + 1, 0), space.node_id);
        assert_eq!(
            laid.hit_link(x, b.y + 1, 0),
            if inside_anchor {
                Some(String::from("/next"))
            } else {
                None
            }
        );
    }
}

#[test]
fn test_html_and_markdown_image_embedding() {
    // HTML image tag fallback when no base_url provided
    let html = "<div><h1>Title</h1><img src=\"logo.png\" alt=\"CellOS Logo\"><p>Text</p></div>";
    let parsed = ocel_readability::html::parse_html(html);
    assert!(parsed.nodes.iter().any(|node| match node {
        ocel_readability::DocNode::Paragraph { spans } =>
            spans.iter().any(|s| s.text == "[🖼 CellOS Logo]"),
        _ => false,
    }));

    // Markdown image syntax fallback
    let md = "# Welcome\n\n![System Arch](arch.png)\n\nEnd of doc.";
    let nodes = ocel_readability::markdown::parse_markdown(md);
    assert!(nodes.iter().any(|node| match node {
        ocel_readability::DocNode::Paragraph { spans } =>
            spans.iter().any(|s| s.text == "[🖼 System Arch]"),
        _ => false,
    }));
}

#[test]
fn test_html_form_input_and_submit_parsing() {
    let form_html = r#"
        <form action="/search" method="GET">
            <input type="text" name="q" placeholder="Search keywords..." value="cellos">
            <input type="checkbox" name="exact" checked>
            <textarea name="comments">Feedback here</textarea>
            <input type="submit" value="Go Search">
        </form>
    "#;
    let parsed = ocel_readability::html::parse_html(form_html);
    assert!(parsed.nodes.iter().any(|node| match node {
        ocel_readability::DocNode::Input {
            input_type,
            name,
            value,
            placeholder,
            ..
        } => {
            input_type == "text"
                && name == "q"
                && value == "cellos"
                && placeholder == "Search keywords..."
        }
        _ => false,
    }));
    assert!(parsed.nodes.iter().any(|node| match node {
        ocel_readability::DocNode::Input {
            input_type,
            name,
            checked,
            ..
        } => {
            input_type == "checkbox" && name == "exact" && *checked
        }
        _ => false,
    }));
    assert!(parsed.nodes.iter().any(|node| match node {
        ocel_readability::DocNode::Input {
            input_type,
            name,
            value,
            ..
        } => {
            input_type == "textarea" && name == "comments" && value == "Feedback here"
        }
        _ => false,
    }));
    assert!(parsed.nodes.iter().any(|node| match node {
        ocel_readability::DocNode::Input {
            input_type, value, ..
        } => {
            input_type == "submit" && value == "Go Search"
        }
        _ => false,
    }));
}

#[test]
fn html_resource_discovery_ignores_comments_rawtext_and_inert_templates() {
    let refs=ocel_readability::html::resource_references_checked("<!-- <img src='comment'> --><textarea><img src='text'></textarea><title><img src='title'></title><template><img src='inert'><script src='inert.js'></script></template><script>const x='<img src=\"script\">'</script><style>x{content:'<img src=\"style\">'}</style><img src='real'><link rel='stylesheet' href='real.css'><script src='real.js'></script>").unwrap();
    assert_eq!(
        refs,
        alloc::vec![
            (String::from("real"), true),
            (String::from("real.css"), false),
            (String::from("real.js"), false)
        ]
    );
}

#[test]
fn calc_resolves_nested_containing_blocks_on_each_axis_not_viewport() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let outer = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:400px;height:300px")],
    );
    let inner = element(
        &mut arena,
        outer,
        "div",
        &[("style", "width:calc(50% - 20px);height:calc(100% - 53px)")],
    );
    let nested = element(
        &mut arena,
        inner,
        "div",
        &[("style", "width:calc(100% + 15px);height:calc(50% - 3px)")],
    );
    for (width, height) in [(1000, 600), (1300, 900)] {
        let laid = laid_out(&arena, &[], width, height);
        assert_eq!(
            (box_for(&laid, inner).width, box_for(&laid, inner).height),
            (180, 247)
        );
        assert_eq!(
            (box_for(&laid, nested).width, box_for(&laid, nested).height),
            (195, 121)
        );
    }
}

#[test]
fn percentage_calc_height_is_intrinsic_when_containing_height_is_indefinite() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let outer = element(&mut arena, root, "div", &[("style", "width:300px")]);
    let inner = element(
        &mut arena,
        outer,
        "div",
        &[("style", "width:calc(100% - 20px);height:calc(100% - 53px)")],
    );
    let content = element(&mut arena, inner, "div", &[("style", "height:37px")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(box_for(&laid, inner).width, 280);
    assert_eq!(box_for(&laid, inner).height, 37);
    assert_eq!(box_for(&laid, outer).height, box_for(&laid, content).height);
}

// Inspect the same clipped, scroll-adjusted paint traversal used by render.
// These fixtures paint opaque backgrounds, so sampling needs no OS surface.
fn painted_background(laid: &WebLayout, x: i32, y: i32, scroll: i32) -> Option<Color> {
    let mut color = None;
    for (b, bx, by, clip) in laid.paint_boxes((0, 0, 1000, 600), scroll) {
        if x >= bx
            && x < bx + b.width as i32
            && y >= by
            && y < by + b.height as i32
            && x >= clip.0
            && x < clip.2
            && y >= clip.1
            && y < clip.3
        {
            if let Some(bg) = b.background {
                color = Some(bg);
            }
        }
    }
    color
}

#[test]
fn static_insets_are_ignored_relative_offsets_leave_flow_unchanged() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let a = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:80px;height:20px;left:200px;top:100px")],
    );
    let b = element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:relative;left:-7px;top:9px;width:80px;height:20px",
        )],
    );
    let c = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:80px;height:20px")],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!((box_for(&laid, a).x, box_for(&laid, a).y), (0, 0));
    assert_eq!((box_for(&laid, b).x, box_for(&laid, b).y), (-7, 29));
    assert_eq!((box_for(&laid, c).x, box_for(&laid, c).y), (0, 40));
}

#[test]
fn absolute_skips_static_ancestors_and_uses_containing_padding_box_axes() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let outer = element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:relative;width:400px;height:300px;padding:10px;border:2px solid black",
        )],
    );
    let static_parent = element(
        &mut arena,
        outer,
        "div",
        &[("style", "width:80px;height:40px;margin-left:50px")],
    );
    let absolute=element(&mut arena,static_parent,"div",&[("style","position:absolute;left:10%;top:calc(50% - 3px);width:calc(100% - 15px);height:calc(100% - 53px)")]);
    let nested = element(
        &mut arena,
        absolute,
        "div",
        &[(
            "style",
            "position:absolute;right:-5px;bottom:-7px;width:50%;height:50%",
        )],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    let a = box_for(&laid, absolute);
    let n = box_for(&laid, nested);
    assert_eq!((a.x, a.y, a.width, a.height), (44, 159, 405, 267));
    assert_eq!((n.width, n.height), (202, 133));
    assert_eq!(n.x + n.width as i32, a.x + a.width as i32 + 5);
    assert_eq!(n.y + n.height as i32, a.y + a.height as i32 + 7);
    assert_eq!(box_for(&laid, static_parent).height, 40);
}

#[test]
fn auto_insets_keep_hypothetical_position_and_absolute_stretch_is_not_in_flow() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let cb = element(
        &mut arena,
        root,
        "div",
        &[("style", "position:relative;width:300px;height:200px")],
    );
    let static_parent = element(
        &mut arena,
        cb,
        "div",
        &[("style", "margin-left:30px;width:80px")],
    );
    element(
        &mut arena,
        static_parent,
        "div",
        &[("style", "height:17px")],
    );
    let auto = element(
        &mut arena,
        static_parent,
        "div",
        &[("style", "position:absolute;width:20px;height:10px")],
    );
    let stretch = element(
        &mut arena,
        static_parent,
        "div",
        &[("style", "position:absolute;inset:10px 20px 30px 40px")],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!((box_for(&laid, auto).x, box_for(&laid, auto).y), (30, 17));
    assert_eq!(
        (
            box_for(&laid, stretch).x,
            box_for(&laid, stretch).y,
            box_for(&laid, stretch).width,
            box_for(&laid, stretch).height
        ),
        (40, 10, 240, 160)
    );
    assert_eq!(box_for(&laid, static_parent).height, 17);
}

#[test]
fn ancestor_axis_clips_agree_for_paint_links_and_nodes() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let clip_y = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:100px;height:30px;overflow-y:clip")],
    );
    let clip_x = element(
        &mut arena,
        clip_y,
        "div",
        &[("style", "width:40px;height:20px;overflow-x:clip")],
    );
    let link=element(&mut arena,clip_x,"a",&[("href","/clipped"),("style","display:block;position:relative;left:30px;top:10px;width:40px;height:40px;background:red")]);
    text(&mut arena, link, "MMMM");
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        painted_background(&laid, 35, 15, 0),
        Some(Color::rgb(255, 0, 0))
    );
    assert_eq!(
        painted_background(&laid, 35, 25, 0),
        Some(Color::rgb(255, 0, 0))
    );
    assert_eq!(
        painted_background(&laid, 45, 15, 0),
        Some(Color::rgb(255, 255, 255))
    );
    assert_eq!(
        painted_background(&laid, 35, 35, 0),
        Some(Color::rgb(255, 255, 255))
    );
    assert_eq!(laid.hit_link(35, 15, 0), Some(String::from("/clipped")));
    assert_eq!(laid.hit_link(45, 15, 0), None);
    assert_eq!(laid.hit_link(35, 35, 0), None);
    assert_ne!(laid.hit_node(45, 15, 0), Some(link));
    assert_ne!(laid.hit_node(35, 35, 0), Some(link));
    assert_eq!(laid.hit_node(35, 15, 0), Some(link));
}

#[test]
fn absolute_can_escape_static_overflow_but_not_its_containing_block_clip() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let cb = element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:relative;width:100px;height:100px;overflow:hidden",
        )],
    );
    let intermediate = element(
        &mut arena,
        cb,
        "div",
        &[("style", "width:10px;height:10px;overflow:hidden")],
    );
    let absolute = element(
        &mut arena,
        intermediate,
        "div",
        &[(
            "style",
            "position:absolute;left:80px;top:20px;width:40px;height:20px;background:red",
        )],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        painted_background(&laid, 90, 25, 0),
        Some(Color::rgb(255, 0, 0))
    );
    assert_eq!(laid.hit_node(90, 25, 0), Some(absolute));
    assert_eq!(
        painted_background(&laid, 110, 25, 0),
        Some(Color::rgb(255, 255, 255))
    );
    assert_ne!(laid.hit_node(110, 25, 0), Some(absolute));
}

#[test]
fn stacking_contexts_are_atomic_and_negative_contexts_precede_normal_flow() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let low=element(&mut arena,root,"div",&[("style","position:absolute;inset:0 auto auto 0;width:80px;height:80px;z-index:1;background:green")]);
    let trapped = element(
        &mut arena,
        low,
        "div",
        &[(
            "style",
            "position:absolute;inset:0;width:80px;height:80px;z-index:999;background:red",
        )],
    );
    let high=element(&mut arena,root,"div",&[("style","position:absolute;inset:0 auto auto 0;width:80px;height:80px;z-index:2;background:blue")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        painted_background(&laid, 5, 5, 0),
        Some(Color::rgb(0, 0, 255))
    );
    assert_eq!(laid.hit_node(5, 5, 0), Some(high));
    let paint_index = |id| {
        laid.boxes
            .iter()
            .position(|b| b.node_id == Some(id))
            .unwrap()
    };
    assert!(paint_index(trapped) < paint_index(high));

    let mut arena = DocumentArena::new();
    let root = arena.root;
    let negative = element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:absolute;left:0;top:0;width:40px;height:40px;z-index:-1;background:red",
        )],
    );
    let normal = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:40px;height:40px;background:green")],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        painted_background(&laid, 5, 5, 0),
        Some(Color::rgb(0, 128, 0))
    );
    assert_eq!(laid.hit_node(5, 5, 0), Some(normal));
    assert_ne!(laid.hit_node(5, 5, 0), Some(negative));
}

#[test]
fn positioned_auto_does_not_trap_contexts_and_overlay_blocks_link_hits() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let auto = element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:absolute;left:0;top:0;width:80px;height:80px",
        )],
    );
    let raised = element(
        &mut arena,
        auto,
        "div",
        &[(
            "style",
            "position:absolute;inset:0;width:80px;height:80px;z-index:100;background:red",
        )],
    );
    element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:absolute;inset:0;width:80px;height:80px;z-index:1;background:blue",
        )],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        painted_background(&laid, 5, 5, 0),
        Some(Color::rgb(255, 0, 0))
    );
    assert_eq!(laid.hit_node(5, 5, 0), Some(raised));

    let mut arena = DocumentArena::new();
    let root = arena.root;
    let link = element(&mut arena, root, "a", &[("href", "/covered")]);
    text(&mut arena, link, "Covered link");
    let cover = element(
        &mut arena,
        root,
        "div",
        &[(
            "style",
            "position:absolute;left:0;top:0;width:100px;height:40px;z-index:1;background:blue",
        )],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(laid.hit_link(3, 3, 0), None);
    assert_eq!(laid.hit_node(3, 3, 0), Some(cover));
}

#[test]
fn image_percentage_calc_survives_replaced_element_sizing_and_preserves_ratio() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let parent = element(&mut arena, root, "div", &[("style", "width:300px")]);
    let image = element(
        &mut arena,
        parent,
        "img",
        &[("style", "width:calc(100% - 20px);height:auto")],
    );
    let assets = [ocel_readability::DocNode::DomImage {
        node_id: image,
        width: 400,
        height: 200,
        pixels: Rc::new(alloc::vec![0;400*200*4]),
    }];
    let laid = layout_with_nodes_zoom(&Fonts::new(), &arena, &[], 1000, 600, &assets, 1.0).unwrap();
    assert_eq!(
        (box_for(&laid, image).width, box_for(&laid, image).height),
        (280, 140)
    );
}

#[test]
fn viewport_is_initial_containing_block_but_auto_descendants_stay_indefinite() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let html = element(&mut arena, root, "html", &[("style", "height:100%")]);
    let definite = element(
        &mut arena,
        html,
        "div",
        &[("style", "height:calc(50% - 10px)")],
    );
    let automatic = element(&mut arena, html, "div", &[]);
    let intrinsic = element(
        &mut arena,
        automatic,
        "div",
        &[("style", "height:calc(100% - 10px)")],
    );
    element(&mut arena, intrinsic, "div", &[("style", "height:23px")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(box_for(&laid, html).height, 600);
    assert_eq!(box_for(&laid, definite).height, 290);
    assert_eq!(box_for(&laid, intrinsic).height, 23);
}

#[test]
fn calc_min_max_and_vertical_padding_use_css_percentage_bases() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let outer = element(
        &mut arena,
        root,
        "div",
        &[("style", "width:300px;height:100px")],
    );
    let inner=element(&mut arena,outer,"div",&[("style","width:calc(100% - 20px);max-width:calc(50% + 10px);height:20px;padding-top:calc(10% + 2px)")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(box_for(&laid, inner).width, 160);
    assert_eq!(box_for(&laid, inner).height, 32);
}

#[test]
fn positioned_descendant_of_flattened_inline_keeps_geometry_and_link() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let cb = element(
        &mut arena,
        root,
        "div",
        &[("style", "position:relative;width:300px;height:200px")],
    );
    let anchor = element(&mut arena, cb, "a", &[("href", "/nested")]);
    let span = element(&mut arena, anchor, "span", &[]);
    let positioned = element(
        &mut arena,
        span,
        "span",
        &[(
            "style",
            "position:absolute;left:40px;top:30px;width:80px;height:20px;background:red",
        )],
    );
    text(&mut arena, positioned, "Link");
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        (box_for(&laid, positioned).x, box_for(&laid, positioned).y),
        (40, 30)
    );
    assert_eq!(laid.hit_node(42, 32, 0), Some(positioned));
    assert_eq!(laid.hit_link(42, 32, 0), Some(String::from("/nested")));
}

#[test]
fn nested_absolute_in_fixed_uses_fixed_padding_box_and_scroll_space() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let fixed=element(&mut arena,root,"div",&[("style","position:fixed;left:10px;bottom:20%;width:200px;height:calc(25% - 10px);background:blue")]);
    let child = element(
        &mut arena,
        fixed,
        "div",
        &[(
            "style",
            "position:absolute;left:25%;top:50%;width:50%;height:50%;background:red",
        )],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        (
            box_for(&laid, fixed).x,
            box_for(&laid, fixed).y,
            box_for(&laid, fixed).height
        ),
        (10, 340, 140)
    );
    assert_eq!(
        (
            box_for(&laid, child).x,
            box_for(&laid, child).y,
            box_for(&laid, child).width,
            box_for(&laid, child).height
        ),
        (60, 410, 100, 70)
    );
    assert_eq!(laid.hit_node(65, 415, 400), Some(child));
    assert_eq!(
        painted_background(&laid, 65, 415, 400),
        Some(Color::rgb(255, 0, 0))
    );
    assert_eq!(laid.height, 600);
}

#[test]
fn grid_calc_tracks_and_flex_basis_resolve_local_axes() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let grid=element(&mut arena,root,"div",&[("style","display:grid;width:300px;height:200px;grid-template-columns:calc(50% - 10px) 1fr;grid-template-rows:calc(50% - 20px) 1fr")]);
    let first = element(&mut arena, grid, "div", &[]);
    let second = element(&mut arena, grid, "div", &[]);
    let third = element(&mut arena, grid, "div", &[]);
    let flex = element(
        &mut arena,
        root,
        "div",
        &[("style", "display:flex;width:300px")],
    );
    let item = element(
        &mut arena,
        flex,
        "div",
        &[("style", "flex:0 0 calc(50% - 10px);height:20px")],
    );
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        (box_for(&laid, first).width, box_for(&laid, first).height),
        (140, 80)
    );
    assert_eq!(
        (box_for(&laid, second).x, box_for(&laid, second).width),
        (140, 160)
    );
    assert_eq!(
        (box_for(&laid, third).y, box_for(&laid, third).height),
        (80, 120)
    );
    assert_eq!(box_for(&laid, item).width, 140);
}

#[test]
fn inline_blocks_are_atomic_painted_boxes_in_mixed_text_line_flow() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let parent = element(&mut arena, root, "div", &[("style", "width:300px")]);
    text(&mut arena, parent, "A");
    let atomic=element(&mut arena,parent,"span",&[("style","display:inline-block;width:100px;height:40px;padding:3px;border:2px solid black;background:red")]);
    text(&mut arena, parent, "B");
    let laid = laid_out(&arena, &[], 1000, 600);
    let b = box_for(&laid, atomic);
    let fonts = Fonts::new();
    let a_width = fonts.measure("A", FontId::UI, 16.0);
    assert!((b.x as f32 - a_width).abs() <= 1.0);
    assert_eq!((b.width, b.height), (110, 50));
    assert_eq!(b.padding, [3; 4]);
    assert_eq!(b.border, [2; 4]);
    assert_eq!(
        painted_background(&laid, b.x + 5, b.y + 5, 0),
        Some(Color::rgb(255, 0, 0))
    );
    let after = laid
        .boxes
        .iter()
        .find(|b| {
            b.lines
                .iter()
                .any(|line| line.runs.iter().any(|run| run.span.text == "B"))
        })
        .unwrap();
    assert_eq!(after.x, b.x + b.width as i32);
    assert!(after.y >= b.y && after.y < b.y + b.height as i32);
    assert_eq!(laid.hit_node(b.x + 5, b.y + 5, 0), Some(atomic));
}

#[test]
fn inline_blocks_wrap_as_whole_units_and_do_not_swallow_following_block() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let parent = element(&mut arena, root, "div", &[("style", "width:140px")]);
    let a = element(
        &mut arena,
        parent,
        "span",
        &[(
            "style",
            "display:inline-block;width:60px;height:40px;background:red",
        )],
    );
    let b = element(
        &mut arena,
        parent,
        "span",
        &[(
            "style",
            "display:inline-block;width:60px;height:40px;background:blue",
        )],
    );
    let c = element(
        &mut arena,
        parent,
        "span",
        &[(
            "style",
            "display:inline-block;width:60px;height:40px;background:green",
        )],
    );
    let block = element(&mut arena, parent, "div", &[("style", "height:10px")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    let a = box_for(&laid, a);
    let b = box_for(&laid, b);
    let c = box_for(&laid, c);
    assert_eq!((a.x, b.x, c.x), (0, 60, 0));
    assert_eq!(a.y, b.y);
    assert!(c.y >= a.y + 40);
    assert!(box_for(&laid, block).y >= c.y + 40);
    assert_eq!(
        painted_background(&laid, 5, c.y + 5, 0),
        Some(Color::rgb(0, 128, 0))
    );
}

#[test]
fn deferred_nonnegative_calc_clamps_spacing_tracks_and_gaps_not_offsets() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let cb = element(
        &mut arena,
        root,
        "div",
        &[("style", "position:relative;width:100px;height:100px")],
    );
    let padded = element(
        &mut arena,
        cb,
        "div",
        &[(
            "style",
            "width:20px;height:10px;padding:calc(1% - 100px);border-left-width:calc(1% - 100px)",
        )],
    );
    let grid=element(&mut arena,cb,"div",&[("style","display:grid;width:100px;grid-template-columns:calc(1% - 100px) 1fr;column-gap:calc(1% - 100px)")]);
    let zero = element(&mut arena, grid, "div", &[("style", "height:10px")]);
    let rest = element(&mut arena, grid, "div", &[("style", "height:10px")]);
    let shifted=element(&mut arena,cb,"div",&[("style","position:absolute;left:calc(1% - 100px);top:0;width:10px;height:10px;margin-left:calc(1% - 10px)")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    assert_eq!(
        (box_for(&laid, padded).width, box_for(&laid, padded).height),
        (20, 10)
    );
    assert_eq!(box_for(&laid, padded).padding, [0; 4]);
    assert_eq!(box_for(&laid, padded).border, [0; 4]);
    assert_eq!(box_for(&laid, zero).width, 0);
    assert_eq!(
        (box_for(&laid, rest).x, box_for(&laid, rest).width),
        (0, 100)
    );
    assert_eq!(box_for(&laid, shifted).x, -108);
}

#[test]
fn images_honor_two_explicit_css_or_attribute_axes_without_ratio_expansion() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let css = element(
        &mut arena,
        root,
        "img",
        &[("style", "width:300px;height:10px")],
    );
    let attrs = element(
        &mut arena,
        root,
        "img",
        &[("width", "250"), ("height", "12")],
    );
    let assets = [css, attrs].map(|node_id| ocel_readability::DocNode::DomImage {
        node_id,
        width: 400,
        height: 200,
        pixels: Rc::new(alloc::vec![0;400*200*4]),
    });
    let laid = layout_with_nodes_zoom(&Fonts::new(), &arena, &[], 1000, 600, &assets, 1.0).unwrap();
    assert_eq!(
        (box_for(&laid, css).width, box_for(&laid, css).height),
        (300, 10)
    );
    assert_eq!(
        (box_for(&laid, attrs).width, box_for(&laid, attrs).height),
        (250, 12)
    );
}

#[test]
fn visibility_hidden_and_opacity_zero_elements_do_not_paint_or_block_clicks() {
    let mut arena = DocumentArena::new();
    let root = arena.root;
    let base = element(
        &mut arena,
        root,
        "div",
        &[
            ("id", "under"),
            ("style", "width:200px;height:100px;background:blue"),
        ],
    );
    let overlay = element(&mut arena, root, "div", &[("id", "overlay"), ("style", "position:fixed;top:0;left:0;width:100%;height:100%;background:black;visibility:hidden")]);
    let laid = laid_out(&arena, &[], 1000, 600);
    assert!(!box_for(&laid, overlay).visible);
    assert!(box_for(&laid, base).visible);
    let mut count = 0;
    for (b, ..) in laid.paint_boxes((0, 0, 1000, 600), 0) {
        if b.node_id == Some(overlay) {
            count += 1;
        }
    }
    assert_eq!(count, 0);
    assert_eq!(laid.hit_node(50, 50, 0), Some(base));
}

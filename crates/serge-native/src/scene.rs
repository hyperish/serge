//! Layout and scene collection: the retained tree becomes `taffy` input,
//! then a `ScenePrimitive` list in paint order (`docs/03-adapters-and-pipeline.md`
//! §1.2).

use serge_core::{Attr, Kind, PaintCmd, Point, Rect, ScenePrimitive};
use serge_native_layout::{LayoutNode, WidthHint, compute};
use serge_native_text::TextSystem;
use serge_style::{Color, Layout, Length, Style, Theme};

use crate::tree::{NKind, NNode, Piece, Run, Tree};

/// The checkbox square's side.
pub(crate) const CHECK: f32 = 18.0;
/// The slider thumb's radius.
pub(crate) const THUMB: f32 = 9.0;

fn px(l: Length) -> f32 {
    l.px().unwrap_or(0.0)
}

/// The content box (inside padding and border).
pub(crate) fn content(n: &NNode) -> Rect {
    let s = &n.style;
    let bx = px(s.padding_x) + px(s.border_width);
    let by = px(s.padding_y) + px(s.border_width);
    Rect::new(
        n.rect.x + bx,
        n.rect.y + by,
        (n.rect.width - 2.0 * bx).max(0.0),
        (n.rect.height - 2.0 * by).max(0.0),
    )
}

/// The box a widget with overflow clips its children to: inside the border,
/// as CSS clips to the padding box. The canvas clips in [`draw`].
fn child_clip(n: &NNode) -> Option<Rect> {
    match n.kind {
        NKind::Widget(Kind::Canvas) => None,
        NKind::Widget(_) if n.style.clips() => Some(n.rect.inset(px(n.style.border_width))),
        _ => None,
    }
}

fn label(n: &NNode) -> (&str, bool) {
    match n.kind {
        NKind::Widget(Kind::Input) if n.input.is_empty() => {
            (n.attr(Attr::Placeholder).map_or("", |v| v.as_str()), true)
        }
        NKind::Widget(Kind::Input) => (n.input.as_str(), false),
        _ => (n.text(), false),
    }
}

/// Whether its box is measured from its text (or its image) rather than laid
/// out from children.
fn measured(n: &NNode) -> bool {
    let NKind::Widget(kind) = n.kind else {
        return false;
    };
    match kind {
        Kind::Text
        | Kind::Button
        | Kind::Input
        | Kind::Checkbox
        | Kind::CodeBlock
        | Kind::Image
        | Kind::Prose
        | Kind::Rule
        | Kind::Break => true,
        _ if kind.is_inline() => true,
        _ => kind.is_rich() && !n.form.mixed,
    }
}

/// Space at the left of a list for its markers, as `serge.css` pads it.
const MARKERS: f32 = 24.0;
/// The width of a disclosure's triangle and the space after it.
const TRIANGLE: f32 = 18.0;
/// The weight of a disclosure's title, as in `serge.css`.
const TITLE: u16 = 600;

/// What a box of the layout is.
#[derive(Clone, Copy)]
enum Slot {
    /// A node of the tree.
    Node(usize),
    /// A run of a node's text.
    Run(usize, usize),
    /// A disclosure's title.
    Title(usize),
    /// Only a part of a node's arrangement.
    Space,
}

/// Works out, before a layout, the runs of the widgets that mix text and
/// widgets, and the numbers of list items; a focus inside a disclosure that
/// was closed goes to its title.
fn arrange(tree: &mut Tree) {
    let mut above = tree.focus;
    while let Some(id) = above {
        let n = tree.node(id);
        above = n.and_then(|n| n.parent);
        if Some(id) != tree.focus && n.is_some_and(NNode::closed) {
            tree.focus = Some(id);
        }
    }
    let ids: Vec<usize> = (0..tree.nodes.len())
        .filter(|id| tree.node(*id).is_some())
        .collect();
    for &id in &ids {
        if let Some(n) = tree.node_mut(id) {
            n.in_run = false;
        }
    }
    for id in ids {
        let n = tree.node(id).expect("alive");
        if n.kind == NKind::Widget(Kind::List) {
            for (i, item) in tree.flat_children(id).into_iter().enumerate() {
                if let Some(item) = tree.node_mut(item) {
                    item.ordinal = i + 1;
                }
            }
            continue;
        }
        if !n.form.mixed {
            continue;
        }
        let flat = tree.text_of(id);
        let inline = |c: usize| match tree.node(c).map(|n| n.kind) {
            Some(NKind::Text) => true,
            Some(NKind::Widget(k)) => k.is_inline(),
            _ => false,
        };
        let mut pieces = Vec::new();
        let mut runs: Vec<Run> = Vec::new();
        // An inline widget is drawn whole, as its text.
        let children = match n.kind {
            NKind::Widget(k) if k.is_inline() => Vec::new(),
            _ => tree.flat_children(id),
        };
        for group in children.chunk_by(|a, b| inline(*a) && inline(*b)) {
            match group {
                // Alone it is a widget like any other, drawn in its own
                // style: a link in a table cell can be clicked.
                [one] if tree.node(*one).is_none_or(|n| n.kind != NKind::Text) => {
                    pieces.push(Piece::Node(*one));
                }
                members => {
                    pieces.push(Piece::Run(runs.len()));
                    runs.push(Run {
                        text: members.iter().map(|m| tree.text_of(*m)).collect(),
                        rect: Rect::default(),
                        members: members.to_vec(),
                    });
                }
            }
        }
        for member in runs.iter().flat_map(|r| &r.members).copied() {
            let mut inside = Vec::new();
            tree.walk(member, &mut |id, _| inside.push(id));
            for id in inside {
                if let Some(n) = tree.node_mut(id) {
                    n.in_run = true;
                }
            }
        }
        let n = tree.node_mut(id).expect("alive");
        n.flat = flat;
        n.pieces = pieces;
        n.runs = runs;
    }
}

/// An image's own size: its file's, or what a browser gives a box of
/// unknown size.
fn image_size(n: &NNode) -> (f32, f32) {
    n.attr(Attr::Source)
        .and_then(|v| v.as_asset()?.size())
        .map_or((300.0, 150.0), |(w, h)| (w.max(1) as f32, h.max(1) as f32))
}

/// Lays out the tree in `width` × `height`; returns canvases whose size
/// changed (their `bounds` signals are set by the caller, outside the
/// borrow).
pub(crate) fn layout(tree: &mut Tree, text: &mut TextSystem) -> Vec<(usize, Rect)> {
    let (width, height) = tree.size;
    arrange(tree);
    // Flatten groups: layout sees widgets and the pieces of their text.
    let mut nodes: Vec<LayoutNode> = Vec::new();
    let mut slots: Vec<Slot> = Vec::new();
    fn push(
        nodes: &mut Vec<LayoutNode>,
        slots: &mut Vec<Slot>,
        slot: Slot,
        style: Style,
        measured: bool,
    ) -> usize {
        nodes.push(LayoutNode {
            style,
            measured,
            children: Vec::new(),
        });
        slots.push(slot);
        nodes.len() - 1
    }
    fn add(tree: &Tree, id: usize, nodes: &mut Vec<LayoutNode>, slots: &mut Vec<Slot>) -> usize {
        let n = tree.node(id).expect("alive");
        let leaf = measured(n);
        let mut style = n.style.clone();
        if n.kind == NKind::Widget(Kind::Image) && style.width == Length::Auto {
            let (w, h) = image_size(n);
            style.width = Length::Px(style.height.px().map_or(w, |set| set * w / h));
        }
        let index = push(nodes, slots, Slot::Node(id), style, leaf);
        if leaf {
            return index;
        }
        let mut children = Vec::new();
        match n.kind {
            NKind::Widget(Kind::List) => {
                // The markers' space, then the items.
                nodes[index].style.layout = Layout::Row;
                nodes[index].style.gap = Length::Px(0.0);
                let space = Style {
                    width: Length::Px(MARKERS),
                    ..Style::default()
                };
                children.push(push(nodes, slots, Slot::Space, space, false));
                let items = Style {
                    grow: 1.0,
                    basis: Length::Px(0.0),
                    min_width: Length::Px(0.0),
                    gap: n.style.gap,
                    ..Style::default()
                };
                let column = push(nodes, slots, Slot::Space, items, false);
                let kids = tree.flat_children(id);
                nodes[column].children = kids
                    .into_iter()
                    .map(|c| add(tree, c, nodes, slots))
                    .collect();
                children.push(column);
            }
            NKind::Widget(Kind::Disclosure) => {
                children.push(push(nodes, slots, Slot::Title(id), Style::default(), true));
                if !n.closed() {
                    let kids = tree.flat_children(id);
                    children.extend(kids.into_iter().map(|c| add(tree, c, nodes, slots)));
                }
            }
            _ if n.form.mixed => {
                for piece in &n.pieces {
                    children.push(match *piece {
                        Piece::Run(i) => {
                            push(nodes, slots, Slot::Run(id, i), Style::default(), true)
                        }
                        Piece::Node(c) => add(tree, c, nodes, slots),
                    });
                }
            }
            _ => {
                let kids = tree.flat_children(id);
                children.extend(kids.into_iter().map(|c| add(tree, c, nodes, slots)));
            }
        }
        nodes[index].children = children;
        index
    }
    let root = tree.root;
    if let Some(r) = tree.node_mut(root) {
        r.style = Style {
            padding_x: Length::Px(0.0),
            padding_y: Length::Px(0.0),
            ..Style::default()
        };
    }
    add(tree, root, &mut nodes, &mut slots);
    let boxes = compute(&nodes, 0, width, Some(height), |i, hint| {
        let max = match hint {
            WidthHint::Exact(w) | WidthHint::AtMost(w) => Some(w),
            WidthHint::Min => Some(1.0),
            WidthHint::Max => None,
        };
        let id = match slots[i] {
            Slot::Node(id) | Slot::Run(id, _) | Slot::Title(id) => id,
            Slot::Space => return (0.0, 0.0),
        };
        let n = tree.node(id).expect("alive");
        let s = &n.style;
        let mut size = |t: &str, max: Option<f32>| {
            text.measure(t, s.font_px(), s.font_weight, s.line_height, max)
        };
        match (slots[i], n.kind) {
            (Slot::Run(_, run), _) => size(&n.runs[run].text, max),
            (Slot::Title(_), _) => {
                let max = max.map(|m| (m - TRIANGLE).max(1.0));
                let (w, h) = text.measure(n.text(), s.font_px(), TITLE, s.line_height, max);
                (TRIANGLE + w, h)
            }
            (_, NKind::Widget(Kind::Checkbox)) => {
                let (w, h) = size(n.text(), max.map(|m| (m - CHECK - px(s.gap)).max(1.0)));
                (CHECK + px(s.gap) + w, h.max(CHECK))
            }
            (_, NKind::Widget(Kind::Input)) => {
                let (t, _) = label(n);
                let (w, h) = size(if t.is_empty() { " " } else { t }, None);
                (w + 2.0, h)
            }
            (_, NKind::Widget(Kind::Rule | Kind::Break)) => (0.0, 1.0),
            (_, NKind::Widget(Kind::Image | Kind::Prose)) => {
                let (w, h) = image_size(n);
                let shown = max.map_or(w, |m| {
                    if matches!(hint, WidthHint::Exact(_)) {
                        m
                    } else {
                        m.min(w)
                    }
                });
                (shown, shown * h / w)
            }
            _ => {
                let (t, _) = label(n);
                size(t, max)
            }
        }
    });
    // Absolute rects.
    let mut resized = Vec::new();
    fn place(
        tree: &mut Tree,
        laid: (&[LayoutNode], &[Slot], &[serge_native_layout::LayoutBox]),
        i: usize,
        ox: f32,
        oy: f32,
        resized: &mut Vec<(usize, Rect)>,
    ) {
        let (nodes, slots, boxes) = laid;
        let b = boxes[i];
        let rect = Rect::new(ox + b.x, oy + b.y, b.width, b.height);
        match slots[i] {
            Slot::Node(id) => {
                if let Some(n) = tree.node_mut(id) {
                    n.rect = rect;
                    if let Some(c) = &n.canvas {
                        let local = Rect::new(0.0, 0.0, rect.width, rect.height);
                        if c.bounds.get_untracked() != local {
                            resized.push((id, local));
                        }
                    }
                }
            }
            Slot::Run(id, run) => {
                let mut members = Vec::new();
                if let Some(run) = tree.node_mut(id).and_then(|n| n.runs.get_mut(run)) {
                    run.rect = rect;
                    members.clone_from(&run.members);
                }
                let mut inside = Vec::new();
                for m in members {
                    tree.walk(m, &mut |id, _| inside.push(id));
                }
                for id in inside {
                    if let Some(n) = tree.node_mut(id) {
                        n.rect = rect;
                    }
                }
            }
            Slot::Title(id) => {
                if let Some(n) = tree.node_mut(id) {
                    n.title = rect;
                }
            }
            Slot::Space => {}
        }
        for &c in &nodes[i].children {
            place(tree, laid, c, rect.x, rect.y, resized);
        }
    }
    let (x, y) = tree.origin;
    place(tree, (&nodes, &slots, &boxes), 0, x, y, &mut resized);
    tree.content_height = boxes[0].height;
    let max_scroll = (tree.content_height - height).max(0.0);
    tree.scroll_y = tree.scroll_y.clamp(0.0, max_scroll);
    resized
}

/// The primitives of the whole window.
pub(crate) fn collect(tree: &Tree, text: &mut TextSystem, theme: &Theme) -> Vec<ScenePrimitive> {
    let (w, h) = tree.size;
    let mut out = vec![ScenePrimitive::Quad {
        rect: Rect::new(tree.origin.0, tree.origin.1, w, h),
        color: theme.background,
        radius: 0.0,
    }];
    let dy = -tree.scroll_y;
    visit(tree, tree.root, text, theme, dy, &mut out);
    out
}

fn shift(r: Rect, dy: f32) -> Rect {
    r.offset(0.0, dy)
}

fn visit(
    tree: &Tree,
    id: usize,
    text: &mut TextSystem,
    theme: &Theme,
    dy: f32,
    out: &mut Vec<ScenePrimitive>,
) {
    let Some(n) = tree.node(id) else { return };
    if let NKind::Widget(kind) = n.kind {
        draw(tree, id, n, kind, text, theme, dy, out);
    }
    let clip = child_clip(n);
    if let Some(r) = clip {
        out.push(ScenePrimitive::PushClip(shift(r, dy)));
    }
    if n.closed() || matches!(n.kind, NKind::Widget(k) if k.is_inline()) {
        // Hidden, or drawn as the widget's own text.
    } else if n.form.mixed {
        for piece in &n.pieces {
            match *piece {
                Piece::Run(i) => draw_run(tree, n, &n.runs[i], text, theme, dy, out),
                Piece::Node(c) => visit(tree, c, text, theme, dy, out),
            }
        }
    } else {
        for &c in &n.children {
            visit(tree, c, text, theme, dy, out);
        }
    }
    if clip.is_some() || matches!(n.kind, NKind::Widget(Kind::Canvas)) {
        out.push(ScenePrimitive::PopClip);
    }
}

/// A run in the style of the widget that holds it, and the focus ring of a
/// link inside it.
fn draw_run(
    tree: &Tree,
    n: &NNode,
    run: &Run,
    text: &mut TextSystem,
    theme: &Theme,
    dy: f32,
    out: &mut Vec<ScenePrimitive>,
) {
    let s = &n.style;
    let r = shift(run.rect, dy);
    let l = text.layout_ref(
        &run.text,
        s.font_px(),
        s.font_weight,
        s.line_height,
        Some(r.width.max(1.0)),
    );
    out.extend(l.primitives(Point::new(r.x, r.y), s.color.resolve(theme)));
    let mut focused = false;
    for m in &run.members {
        tree.walk(*m, &mut |id, n| {
            focused |= tree.focus == Some(id) && n.focusable();
        });
    }
    if focused {
        out.push(ScenePrimitive::Border {
            rect: r,
            color: theme.focus,
            width: 2.0,
            radius: 0.0,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    tree: &Tree,
    id: usize,
    n: &NNode,
    kind: Kind,
    text: &mut TextSystem,
    theme: &Theme,
    dy: f32,
    out: &mut Vec<ScenePrimitive>,
) {
    let s = &n.style;
    let rect = shift(n.rect, dy);
    let radius = px(s.radius);
    let hovered = tree.hover == Some(id);
    let pressed = tree.pressed == Some(id) && hovered;
    let disabled = n.flag(Attr::Disabled);
    // Theme roles become this window's colors here, so a theme change only
    // needs a new frame.
    let fg = s.color.resolve(theme);
    let mut bg = s.background.resolve(theme);
    if kind == Kind::Button && !disabled {
        if pressed {
            bg = bg.mix(Color::BLACK, 0.18);
        } else if hovered {
            bg = bg.mix(Color::BLACK, 0.08);
        }
    }
    if disabled {
        bg = bg.with_alpha(f32::from(bg.a) / 255.0 * 0.5);
    }
    if bg.a > 0 && kind != Kind::Slider {
        out.push(ScenePrimitive::Quad {
            rect,
            color: bg,
            radius,
        });
    }
    let focused = tree.focus == Some(id);
    let (bw, bc) = if focused && n.focusable() {
        (2.0, theme.focus)
    } else {
        (px(s.border_width), s.border_color.resolve(theme))
    };
    if bw > 0.0 && bc.a > 0 {
        out.push(ScenePrimitive::Border {
            rect: if focused { shift(n.target(), dy) } else { rect },
            color: bc,
            width: bw,
            radius,
        });
    }
    let c = shift(content(n), dy);
    let size = s.font_px();
    let weight = s.font_weight;
    let line = s.line_height;
    if kind == Kind::ListItem && n.ordinal > 0 {
        let ordered = parent_widget(tree, n).is_some_and(|p| p.form.ordered);
        let marker = if ordered {
            format!("{}.", n.ordinal)
        } else {
            "•".to_owned()
        };
        let l = text.layout_ref(&marker, size, weight, line, None);
        out.extend(l.primitives(Point::new(rect.x - 8.0 - l.width, c.y), fg));
    }
    match kind {
        Kind::View
        | Kind::Stack
        | Kind::Card
        | Kind::List
        | Kind::Table
        | Kind::TableHead
        | Kind::TableBody
        | Kind::SkipLink
        | Kind::Quote
        | Kind::Rule
        | Kind::Break => {}
        // Its runs are drawn with its children.
        Kind::Heading | Kind::Paragraph | Kind::ListItem | Kind::TableCell if n.form.mixed => {}
        Kind::TableRow => out.push(ScenePrimitive::Quad {
            rect: Rect::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0),
            color: theme.border,
            radius: 0.0,
        }),
        // Its place, and what it shows in words.
        Kind::Image | Kind::Prose => {
            out.push(ScenePrimitive::Quad {
                rect,
                color: theme.code_background,
                radius,
            });
            out.push(ScenePrimitive::Border {
                rect,
                color: theme.border,
                width: 1.0,
                radius,
            });
            let words = match kind {
                Kind::Image => n.attr(Attr::Alt).map_or("", |v| v.as_str()),
                _ => n.text(),
            };
            let small = 14.0;
            let l = text.layout_ref(words, small, 400, line, Some((c.width - 16.0).max(1.0)));
            out.push(ScenePrimitive::PushClip(rect));
            out.extend(l.primitives(Point::new(c.x + 8.0, c.y + 8.0), theme.muted));
            out.push(ScenePrimitive::PopClip);
        }
        Kind::Disclosure => {
            let t = shift(n.title, dy);
            let l = text.layout_ref(
                n.text(),
                size,
                TITLE,
                line,
                Some((t.width - TRIANGLE).max(1.0)),
            );
            out.extend(l.primitives(Point::new(t.x + TRIANGLE, t.y), fg));
            let (x, y) = (t.x + 3.0, t.y + size * line / 2.0);
            let points = if n.closed() {
                vec![
                    Point::new(x + 1.0, y - 5.0),
                    Point::new(x + 8.0, y),
                    Point::new(x + 1.0, y + 5.0),
                ]
            } else {
                vec![
                    Point::new(x, y - 3.0),
                    Point::new(x + 10.0, y - 3.0),
                    Point::new(x + 5.0, y + 4.0),
                ]
            };
            out.push(ScenePrimitive::Polygon { points, color: fg });
        }
        Kind::Text
        | Kind::Link
        | Kind::Heading
        | Kind::Paragraph
        | Kind::Strong
        | Kind::Em
        | Kind::Code
        | Kind::Span
        | Kind::Strike
        | Kind::CodeBlock
        | Kind::ListItem
        | Kind::TableCell => {
            let l = text.layout_ref(n.text(), size, weight, line, Some(c.width.max(1.0)));
            out.extend(l.primitives(Point::new(c.x, c.y), fg));
            if kind == Kind::Link && hovered {
                out.push(ScenePrimitive::Quad {
                    rect: Rect::new(c.x, c.y + l.height - 2.0, l.width, 1.0),
                    color: fg,
                    radius: 0.0,
                });
            }
        }
        Kind::Button => {
            let l = text.layout_ref(n.text(), size, weight, line, Some(c.width.max(1.0)));
            let origin = Point::new(
                c.x + (c.width - l.width) / 2.0,
                c.y + (c.height - l.height) / 2.0,
            );
            let color = if disabled { fg.with_alpha(0.6) } else { fg };
            out.extend(l.primitives(origin, color));
        }
        Kind::Input => {
            let (t, placeholder) = label(n);
            let l = text.layout_ref(t, size, weight, line, None);
            let y = c.y + (c.height - l.height) / 2.0;
            out.push(ScenePrimitive::PushClip(c));
            out.extend(l.primitives(
                Point::new(c.x, y),
                if placeholder { theme.muted } else { fg },
            ));
            if focused {
                let x = if placeholder {
                    c.x
                } else {
                    c.x + l.width + 1.0
                };
                out.push(ScenePrimitive::Quad {
                    rect: Rect::new(x, y + 2.0, 1.5, (l.height - 4.0).max(8.0)),
                    color: fg,
                    radius: 0.0,
                });
            }
            out.push(ScenePrimitive::PopClip);
        }
        Kind::Checkbox => {
            let checked = n.flag(Attr::Checked);
            let b = Rect::new(c.x, c.y + (c.height - CHECK) / 2.0, CHECK, CHECK);
            if checked {
                out.push(ScenePrimitive::Quad {
                    rect: b,
                    color: theme.primary,
                    radius: 4.0,
                });
                out.push(ScenePrimitive::Line {
                    points: vec![
                        Point::new(b.x + 4.0, b.y + 9.5),
                        Point::new(b.x + 7.5, b.y + 13.0),
                        Point::new(b.x + 14.0, b.y + 5.5),
                    ],
                    color: theme.on_primary,
                    width: 2.0,
                });
            } else {
                out.push(ScenePrimitive::Quad {
                    rect: b,
                    color: theme.surface,
                    radius: 4.0,
                });
                out.push(ScenePrimitive::Border {
                    rect: b,
                    color: if hovered { theme.primary } else { theme.border },
                    width: 1.5,
                    radius: 4.0,
                });
            }
            let x = c.x + CHECK + px(s.gap);
            let l = text.layout_ref(n.text(), size, weight, line, Some((c.right() - x).max(1.0)));
            out.extend(l.primitives(Point::new(x, c.y + (c.height - l.height) / 2.0), fg));
        }
        Kind::Slider => {
            let (lo, hi) = (n.num(Attr::Min, 0.0), n.num(Attr::Max, 1.0));
            let v = n.num(Attr::Value, lo);
            let t = if hi > lo {
                ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track = slider_track(n, dy);
            let cy = track.y + track.height / 2.0;
            out.push(ScenePrimitive::Quad {
                rect: track,
                color: theme.border,
                radius: 2.0,
            });
            let fx = track.x + t * track.width;
            out.push(ScenePrimitive::Quad {
                rect: Rect::new(track.x, track.y, fx - track.x, track.height),
                color: theme.primary,
                radius: 2.0,
            });
            let thumb = Rect::new(fx - THUMB, cy - THUMB, THUMB * 2.0, THUMB * 2.0);
            out.push(ScenePrimitive::Quad {
                rect: thumb,
                color: theme.surface,
                radius: THUMB,
            });
            out.push(ScenePrimitive::Border {
                rect: thumb,
                color: theme.primary,
                width: if hovered || tree.drag == Some(id) {
                    3.0
                } else {
                    2.0
                },
                radius: THUMB,
            });
        }
        Kind::ProgressBar => {
            let v = n.num(Attr::Value, 0.0).clamp(0.0, 1.0);
            out.push(ScenePrimitive::Quad {
                rect: Rect::new(rect.x, rect.y, rect.width * v, rect.height),
                color: theme.primary,
                radius,
            });
        }
        Kind::Canvas => {
            out.push(ScenePrimitive::PushClip(rect));
            if let Some(slot) = &n.viewport {
                let size = serge_core::viewport::Extent::pixels(rect, tree.scale);
                out.push(ScenePrimitive::ExternalTexture {
                    key: slot.frame(size),
                    rect,
                });
            }
            if let Some(cv) = &n.canvas {
                for cmd in &cv.commands {
                    paint_cmd(cmd, rect.x, rect.y, text, out);
                }
            }
            // PopClip after the children (see `visit`).
        }
    }
}

/// The widget `n` is written in, past regions and lists.
fn parent_widget<'a>(tree: &'a Tree, n: &NNode) -> Option<&'a NNode> {
    let mut parent = tree.node(n.parent?)?;
    while parent.kind == NKind::Group {
        parent = tree.node(parent.parent?)?;
    }
    Some(parent)
}

/// The slider's track in window coordinates.
pub(crate) fn slider_track(n: &NNode, dy: f32) -> Rect {
    let c = content(n);
    let cy = c.y + c.height / 2.0 + dy;
    Rect::new(c.x + THUMB, cy - 2.0, (c.width - 2.0 * THUMB).max(1.0), 4.0)
}

fn paint_cmd(
    cmd: &PaintCmd,
    ox: f32,
    oy: f32,
    text: &mut TextSystem,
    out: &mut Vec<ScenePrimitive>,
) {
    let p = |q: &Point| Point::new(q.x + ox, q.y + oy);
    match cmd {
        PaintCmd::FillRect {
            rect,
            color,
            radius,
        } => out.push(ScenePrimitive::Quad {
            rect: rect.offset(ox, oy),
            color: *color,
            radius: *radius,
        }),
        PaintCmd::StrokeRect { rect, color, width } => out.push(ScenePrimitive::Border {
            rect: rect.offset(ox, oy),
            color: *color,
            width: *width,
            radius: 0.0,
        }),
        PaintCmd::Polyline {
            points,
            color,
            width,
        } => out.push(ScenePrimitive::Line {
            points: points.iter().map(p).collect(),
            color: *color,
            width: *width,
        }),
        PaintCmd::FillPolygon { points, color } => out.push(ScenePrimitive::Polygon {
            points: points.iter().map(p).collect(),
            color: *color,
        }),
        PaintCmd::Text {
            origin,
            text: t,
            size,
            color,
        } => {
            let l = text.layout_ref(t, *size, 400, serge_style::LINE_HEIGHT, None);
            out.extend(l.primitives(p(origin), *color));
        }
    }
}

/// The interactive widget under `(x, y)` (window coordinates), innermost
/// first. A widget clipped away by an ancestor's overflow is not hit.
pub(crate) fn hit(tree: &Tree, x: f32, y: f32) -> Option<usize> {
    fn visit(tree: &Tree, id: usize, p: Point, found: &mut Option<usize>) {
        let Some(n) = tree.node(id) else { return };
        if n.focusable() && !n.in_run && n.target().contains(p) {
            *found = Some(id);
        }
        if n.closed() || child_clip(n).is_some_and(|r| !r.contains(p)) {
            return;
        }
        for &c in &n.children {
            visit(tree, c, p, found);
        }
    }
    let p = Point::new(x, y + tree.scroll_y);
    let mut found = None;
    visit(tree, tree.root, p, &mut found);
    found
}

//! The content widgets on the native runtime: a page of text is drawn
//! simply, read by a screen reader with its structure, and used with the
//! pointer and the keyboard.
#![cfg(not(target_arch = "wasm32"))]
#![allow(missing_docs)]

use accesskit::{Action, ActionRequest, Live, Node, NodeId, Role as Access, TreeId, TreeUpdate};
use hyve::prelude::*;
use serge::prelude::*;
use serge::testing::{Headless, Key};
use serge::{Kind, ScenePrimitive, Theme};
use serge_native_cpu::CpuRenderer;

#[path = "support/content.rs"]
mod content;

#[path = "support/document.rs"]
mod document;

fn page() -> Headless {
    Headless::new(480.0, 1200.0, || ui! { content::Content {} })
}

fn tree(h: &Headless) -> TreeUpdate {
    h.settle();
    h.ui().accessibility_tree("Guide", 1.0)
}

fn of_role(t: &TreeUpdate, role: Access) -> Vec<(NodeId, &Node)> {
    let found = t.nodes.iter().filter(|(_, n)| n.role() == role);
    found.map(|(id, n)| (*id, n)).collect()
}

fn labels(t: &TreeUpdate, role: Access) -> Vec<&str> {
    let found = of_role(t, role).into_iter();
    found.map(|(_, n)| n.label().unwrap_or("")).collect()
}

#[test]
fn a_screen_reader_gets_the_structure() {
    let h = page();
    let t = tree(&h);
    assert_eq!(labels(&t, Access::Navigation), ["Site"]);
    assert_eq!(of_role(&t, Access::Main).len(), 1);
    let headings: Vec<_> = of_role(&t, Access::Heading)
        .into_iter()
        .map(|(_, n)| (n.level().unwrap(), n.label().unwrap()))
        .collect();
    assert_eq!(
        headings,
        [
            (1, "The hyve guide"),
            (2, "Install"),
            (3, "On Linux"),
            (2, "Next"),
            (2, "Section"),
            (4, "Section"),
            (2, "Section")
        ]
    );
    assert_eq!(
        labels(&t, Access::Link),
        ["Docs", "the routing guide", "Docs"]
    );
    // The image has its words; the decorative line is left out.
    let images = of_role(&t, Access::Image);
    assert_eq!(images[0].1.label(), Some("The first screen"));
    assert!(!images[0].1.is_hidden() && images[1].1.is_hidden());
    assert_eq!(labels(&t, Access::Table), ["", "", "", "Flags"]);
    assert_eq!(of_role(&t, Access::Row).len(), 6);
    assert_eq!(labels(&t, Access::ColumnHeader), ["Flag", "Meaning"]);
    assert_eq!(labels(&t, Access::RowHeader), ["Cell", "--port", "--open"]);
    assert_eq!(of_role(&t, Access::List).len(), 5);
    assert_eq!(of_role(&t, Access::ListItem).len(), 6);
    let status = of_role(&t, Access::Status);
    assert_eq!(status[0].1.live(), Some(Live::Polite));
    let closed = of_role(&t, Access::DisclosureTriangle);
    assert_eq!(closed[0].1.is_expanded(), Some(false));
    assert_eq!(closed[1].1.is_expanded(), Some(true));
    // Every child named is a node of the tree, once.
    let mut ids: Vec<_> = t.nodes.iter().map(|(id, _)| *id).collect();
    for (_, n) in &t.nodes {
        for c in n.children() {
            assert!(ids.contains(c), "a child outside the tree");
        }
    }
    let before = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), before);
    // A web page's skip link is not a widget of a window.
    assert!(!h.shows("Skip to content"));
}

#[test]
fn a_sentence_is_one_text_that_follows_its_parts() {
    let n = signal(1);
    let h = Headless::new(200.0, 300.0, move || {
        ui! {
            View {
                Paragraph {
                    "Run " Code { "hyve dev" } " {n()} times"
                    if n() > 1 { Strong { " or more" } }
                    "."
                }
                Text { "After" }
            }
        }
    });
    assert!(h.shows("Run hyve dev 1 times."), "{:?}", h.texts());
    let (one, after) = (
        h.rect_of("Run hyve dev 1 times.").unwrap(),
        h.rect_of("After").unwrap(),
    );
    assert!(after.y >= one.bottom() - 0.5, "{one:?} {after:?}");
    n.set(1_000_000_000);
    h.settle();
    let text = "Run hyve dev 1000000000 times or more.";
    let more = h.rect_of(text).unwrap();
    assert!(more.height > one.height * 1.5, "it did not wrap: {more:?}");
    let after = h.rect_of("After").unwrap();
    assert!(after.y >= more.bottom() - 0.5, "{more:?} {after:?}");
}

#[test]
fn a_disclosure_opens_with_the_pointer_the_keyboard_and_a_reader() {
    let h = Headless::new(300.0, 300.0, || {
        ui! {
            View {
                Disclosure { summary: "More", Button { text: "Inside", clicked => {} } }
                Text { "After" }
            }
        }
    });
    assert!(!h.shows("Inside"));
    let closed = h.rect_of("After").unwrap().y;
    h.click_text("More");
    assert!(h.shows("Inside"));
    assert!(h.rect_of("After").unwrap().y > closed + 10.0);
    // A click on what it shows leaves it open; closing it hides that from
    // the keyboard too.
    h.click_text("Inside");
    assert!(h.shows("Inside"));
    let id = of_role(&tree(&h), Access::DisclosureTriangle)[0].0;
    h.click_text("More");
    assert!(!h.shows("Inside"));
    for _ in 0..3 {
        h.press(Key::Tab);
        assert_eq!(tree(&h).focus, id);
    }
    h.press(Key::Enter);
    assert!(h.shows("Inside"));
    let act = |action| {
        h.ui().accessibility_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data: None,
        });
        h.settle();
    };
    act(Action::Expand);
    assert!(h.shows("Inside"));
    act(Action::Collapse);
    assert!(!h.shows("Inside"));
}

/// Hiding what has the focus must not leave the keyboard on a widget nobody
/// sees.
#[test]
fn closing_a_disclosure_takes_the_focus_out_of_it() {
    let clicks = signal(0);
    let h = Headless::new(300.0, 300.0, move || {
        ui! {
            Disclosure { summary: "More", open: true,
                Button { text: "Inside", clicked => { clicks.update(|n| *n += 1); } }
            }
        }
    });
    h.press(Key::Tab);
    h.press(Key::Tab);
    h.press(Key::Enter);
    assert_eq!(clicks(), 1);
    let id = of_role(&tree(&h), Access::DisclosureTriangle)[0].0;
    h.ui().accessibility_action(ActionRequest {
        action: Action::Collapse,
        target_tree: TreeId::ROOT,
        target_node: id,
        data: None,
    });
    assert_eq!(tree(&h).focus, id);
}

/// A link in a sentence is opened with the keyboard; a link alone in a cell
/// or an item is clicked like any other.
#[test]
fn links_in_text_are_reached() {
    let h = Headless::new(400.0, 300.0, || {
        ui! {
            View {
                Paragraph { "See " Link { to: "https://example.com/a", "this" } "." }
                List { ListItem { Link { to: "https://example.com/b", "that" } } }
            }
        }
    });
    h.press(Key::Tab);
    h.press(Key::Enter);
    assert_eq!(h.opened_urls(), ["https://example.com/a"]);
    h.click_text("that");
    assert_eq!(h.opened_urls().last().unwrap(), "https://example.com/b");
    assert_eq!(h.opened_urls().len(), 2);
}

/// A link around an image or a card shows and says what is in it.
#[test]
fn a_link_around_other_widgets_is_their_text() {
    let h = Headless::new(400.0, 300.0, || {
        ui! {
            View {
                Link { to: "https://example.com/", Image {
                    src: WebAsset::new("/logo.svg").with_size(20, 20), alt: "Home",
                } }
                Link { to: "https://example.com/card", Card { Text { "Card" } } }
            }
        }
    });
    assert_eq!(labels(&tree(&h), Access::Link), ["Home", "Card"]);
    h.click_text("Home");
    h.click_text("Card");
    assert_eq!(h.opened_urls().len(), 2, "{:?}", h.opened_urls());
}

#[test]
fn lists_images_and_tables_keep_their_shape() {
    let h = page();
    let w = |k: Kind| -> Vec<Rect> { h.ui().widgets(k).into_iter().map(|(r, _)| r).collect() };
    // After the three sections' own.
    let after = |k: Kind| w(k).split_off(3);
    let (lists, items) = (after(Kind::List), after(Kind::ListItem));
    // Items start after the markers, and a list inside an item again.
    assert!((items[0].x - lists[0].x - 24.0).abs() < 0.5);
    assert!((lists[1].x - items[1].x).abs() < 0.5);
    let images = w(Kind::Image);
    assert!((images[0].width - 320.0).abs() < 0.5);
    assert!((images[0].height - 180.0).abs() < 0.5, "{:?}", images[0]);
    assert!((images[1].width - 20.0).abs() < 0.5);
    assert!((images[1].height - 2.0).abs() < 0.5);
    // Columns line up over the rows.
    let cells = after(Kind::TableCell);
    assert_eq!(cells.len(), 6);
    for row in cells.chunks(2) {
        assert!((row[0].x - cells[0].x).abs() < 0.5);
        assert!((row[1].x - cells[1].x).abs() < 0.5);
    }
}

/// An image of a size the window cannot hold shrinks and keeps its shape.
#[test]
fn a_large_image_fits_the_window() {
    let h = Headless::new(200.0, 400.0, || {
        ui! { View { Image { src: WebAsset::new("/a.png").with_size(800, 400), alt: "A" } } }
    });
    let (r, _) = h.ui().widgets(Kind::Image)[0].clone();
    assert!((r.width - 200.0).abs() < 0.5, "{r:?}");
    assert!((r.height - 100.0).abs() < 0.5, "{r:?}");
}

/// With `SERGE_SNAPSHOT_DIR` set, the frames are written there as PPM files
/// to look at.
#[test]
fn the_page_is_drawn_in_both_themes() {
    for (name, theme) in [("light", Theme::LIGHT), ("dark", Theme::DARK)] {
        let h = Headless::with_theme(Scope::root(), theme, 480.0, 1200.0, || {
            ui! { content::Content {} }
        });
        let scene = h.settle();
        let depth = scene.iter().fold(0, |d, p| match p {
            ScenePrimitive::PushClip(_) => d + 1,
            ScenePrimitive::PopClip => d - 1,
            _ => d,
        });
        assert_eq!(depth, 0, "clips are not balanced");
        let frame = CpuRenderer::new().render(&scene, 960, 2400, 2.0);
        if let Ok(dir) = std::env::var("SERGE_SNAPSHOT_DIR") {
            let mut out = format!("P6\n{} {}\n255\n", frame.width, frame.height).into_bytes();
            for p in frame.rgba.as_chunks::<4>().0 {
                out.extend_from_slice(&p[..3]);
            }
            let file = std::path::Path::new(&dir).join(format!("content-{name}.ppm"));
            std::fs::write(file, out).unwrap();
        }
    }
}

/// `Prose` is for the web in this version: a window shows where the page
/// would be and what it is called, and says so once.
#[test]
fn a_document_is_a_named_place_in_a_window() {
    let h = Headless::new(480.0, 600.0, || {
        ui! {
            View {
                document::Guide {}
                Text { "After" }
            }
        }
    });
    let title = document::guide().title;
    assert!(h.shows(title), "{:?}", h.texts());
    assert!(!h.shows("Open it"), "{:?}", h.texts());
    let (place, after) = (h.rect_of(title).unwrap(), h.rect_of("After").unwrap());
    assert!(after.y >= place.bottom() - 0.5, "{place:?} {after:?}");
    let t = tree(&h);
    assert_eq!(labels(&t, Access::Document), [title]);
    let warnings = serge_core::warnings();
    let said = warnings.iter().filter(|w| w.contains("`Prose`")).count();
    assert_eq!(said, 1, "{warnings:#?}");
}

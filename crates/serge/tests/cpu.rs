//! CPU frame-buffer snapshots of the README counter and of theme colors
//! (font-independent: colors at known places, and ink inside the text's box).
#![cfg(not(target_arch = "wasm32"))]
#![allow(missing_docs)]

use hyve::prelude::*;
use serge::prelude::*;
use serge::testing::Headless;
use serge::{Kind, Rect, Theme};
use serge_native_cpu::{CpuRenderer, Frame};

#[component]
pub fn CounterCard() -> Element {
    let mut count = signal(0);
    ui! {
        Card { padding: 16px, gap: 12px,
            Text { "Count: {count()}" }
            Button { text: "Increment", clicked => { count += 1; } }
        }
    }
}

/// With `SERGE_SNAPSHOT_DIR` set, frames are written there as PPM files to
/// look at.
fn dump(f: &Frame, name: &str) {
    if let Ok(dir) = std::env::var("SERGE_SNAPSHOT_DIR") {
        let mut out = format!("P6\n{} {}\n255\n", f.width, f.height).into_bytes();
        for p in f.rgba.as_chunks::<4>().0 {
            out.extend_from_slice(&p[..3]);
        }
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.ppm")), out).unwrap();
    }
}

fn rgb(f: &Frame, x: f32, y: f32, scale: f32) -> [u8; 3] {
    let p = f.pixel((x * scale) as u16, (y * scale) as u16);
    [p[0], p[1], p[2]]
}

fn ink(f: &Frame, r: Rect, scale: f32, bg: [u8; 3]) -> usize {
    let mut n = 0;
    for y in (r.y * scale) as u16..(r.bottom() * scale) as u16 {
        for x in (r.x * scale) as u16..(r.right() * scale) as u16 {
            let p = f.pixel(x, y);
            if [p[0], p[1], p[2]] != bg {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn the_counter_renders_on_the_cpu() {
    for scale in [1.0_f32, 2.0] {
        let h = Headless::new(320.0, 200.0, || ui! { CounterCard {} });
        let mut r = CpuRenderer::new();
        let frame = r.render(
            &h.settle(),
            (320.0 * scale) as u16,
            (200.0 * scale) as u16,
            scale,
        );
        dump(&frame, &format!("counter@{scale}x"));
        let t = Theme::LIGHT;
        let c = |c: Color| [c.r, c.g, c.b];
        // Window background outside the card, card surface inside it.
        let text = h.rect_of("Count: 0").expect("text");
        let button = h.rect_of("Increment").expect("button");
        assert_eq!(rgb(&frame, 318.0, 198.0, scale), c(t.background));
        assert_eq!(rgb(&frame, text.x - 8.0, text.y + 2.0, scale), c(t.surface));
        // The button is the primary color away from its label and corners.
        assert_eq!(
            rgb(&frame, button.x + 4.0, button.center().y, scale),
            c(t.primary)
        );
        // Glyphs leave ink inside the text box (any font).
        assert!(
            ink(&frame, text, scale, c(t.surface)) > 20,
            "no text ink at scale {scale}"
        );

        // A click repaints the new count in the same place.
        h.click_text("Increment");
        let after = r.render(
            &h.settle(),
            (320.0 * scale) as u16,
            (200.0 * scale) as u16,
            scale,
        );
        let text2 = h.rect_of("Count: 1").expect("updated text");
        assert_eq!((text2.x, text2.y), (text.x, text.y));
        assert_ne!(frame, after, "the frame changed");
    }
}

/// A tint of the accent, as an item (a path is a fixed property value).
const TINT: StyleColor = ThemeColor::Primary.with_alpha(0.1);

#[component]
pub fn SyncedNote() -> Element {
    ui! {
        Card { padding: 16px, gap: 8px,
            View { height: 6px, background: ThemeColor::Primary }
            Text { font_size: 24px, font_weight: 700, color: ThemeColor::Primary, "Synced" }
            Text { font_size: 24px, color: ThemeColor::Muted, "Saved a moment ago" }
            View { height: 24px, background: self::TINT, border_width: 1px, border_color: ThemeColor::Primary }
        }
    }
}

/// The pixel in `r` farthest from `bg`: the glyphs' full color.
fn darkest_ink(f: &Frame, r: Rect, scale: f32, bg: [u8; 3]) -> [u8; 3] {
    let dist = |p: [u8; 3]| -> u32 { (0..3).map(|i| u32::from(p[i].abs_diff(bg[i]))).sum() };
    let mut best = bg;
    for y in (r.y * scale) as u16..(r.bottom() * scale) as u16 {
        for x in (r.x * scale) as u16..(r.right() * scale) as u16 {
            let p = f.pixel(x, y);
            let p = [p[0], p[1], p[2]];
            if dist(p) > dist(best) {
                best = p;
            }
        }
    }
    best
}

fn near(a: [u8; 3], b: [u8; 3], tolerance: u8) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= tolerance)
}

#[test]
fn theme_colors_follow_the_theme_on_the_cpu() {
    let c = |c: Color| [c.r, c.g, c.b];
    let scale = 2.0_f32;
    for (name, t, other) in [
        ("light", Theme::LIGHT, Theme::DARK),
        ("dark", Theme::DARK, Theme::LIGHT),
    ] {
        let h = Headless::with_theme(Scope::root(), t, 360.0, 240.0, || ui! { SyncedNote {} });
        let mut r = CpuRenderer::new();
        let frame = r.render(
            &h.settle(),
            (360.0 * scale) as u16,
            (240.0 * scale) as u16,
            scale,
        );
        dump(&frame, &format!("theme-{name}@{scale}x"));
        let synced = h.rect_of("Synced").expect("accent text");
        let saved = h.rect_of("Saved a moment ago").expect("muted text");
        let views = h.ui().widgets(Kind::View);
        let (bar, tint) = (views[0].0, views[1].0);

        // The card is the theme's surface; the accent bar its primary.
        assert_eq!(
            rgb(&frame, synced.x - 8.0, synced.y, scale),
            c(t.surface),
            "{name}"
        );
        assert_eq!(
            rgb(&frame, bar.center().x, bar.center().y, scale),
            c(t.primary),
            "{name}"
        );
        // Text in the accent and in the muted color, not the other theme's.
        let accent = darkest_ink(&frame, synced, scale, c(t.surface));
        assert!(
            near(accent, c(t.primary), 8),
            "{name}: accent text {accent:?}"
        );
        let muted = darkest_ink(&frame, saved, scale, c(t.surface));
        assert!(near(muted, c(t.muted), 8), "{name}: muted text {muted:?}");
        assert!(
            !near(muted, c(other.muted), 8),
            "{name}: muted text {muted:?}"
        );
        // The tint is the accent at 10% over the surface, inside its border.
        let tinted = rgb(&frame, tint.center().x, tint.center().y, scale);
        let expected = c(t.surface.mix(t.primary, 0.1));
        assert!(
            near(tinted, expected, 2),
            "{name}: tint {tinted:?}, expected {expected:?}"
        );
        assert_eq!(
            rgb(&frame, tint.x + 0.25, tint.center().y, scale),
            c(t.primary),
            "{name}"
        );
    }
}

/// Styles keep theme roles until the scene is collected, so switching the
/// theme (the OS went dark) only draws a new frame: same widgets, new colors.
#[test]
fn a_theme_switch_repaints_without_rebuilding() {
    let c = |c: Color| [c.r, c.g, c.b];
    let h = Headless::new(360.0, 240.0, || ui! { SyncedNote {} });
    let mut r = CpuRenderer::new();
    let light = r.render(&h.settle(), 360, 240, 1.0);
    let bar = h.ui().widgets(Kind::View)[0].0;
    assert_eq!(
        rgb(&light, bar.center().x, bar.center().y, 1.0),
        c(Theme::LIGHT.primary)
    );
    assert_eq!(h.ui().theme(), Theme::LIGHT);
    h.ui().set_theme(Theme::DARK);
    assert!(h.ui().needs_frame());
    let dark = r.render(&h.settle(), 360, 240, 1.0);
    assert_eq!(h.ui().widgets(Kind::View)[0].0, bar, "same layout");
    assert_eq!(
        rgb(&dark, bar.center().x, bar.center().y, 1.0),
        c(Theme::DARK.primary)
    );
    assert_eq!(rgb(&dark, 358.0, 238.0, 1.0), c(Theme::DARK.background));
}

const RED: [u8; 3] = [208, 32, 32];

#[component]
pub fn Clipped() -> Element {
    ui! {
        View { padding: 20px,
            View { width: 100px, height: 60px, overflow: Overflow::Hidden,
                Button { position: Position::Absolute, top: 40px, left: 50px,
                    width: 120px, height: 80px, background: Color::hex(0xd02020), text: "Go" }
            }
        }
    }
}

#[component]
pub fn Overflowing() -> Element {
    ui! {
        View { padding: 20px,
            View { width: 100px, height: 60px,
                Button { position: Position::Absolute, top: 40px, left: 50px,
                    width: 120px, height: 80px, background: Color::hex(0xd02020), text: "Go" }
            }
        }
    }
}

#[test]
fn overflow_clips_drawing_and_hits_of_an_absolute_child() {
    // The button sits at its insets inside the 100 × 60 box at (20, 20):
    // (70, 60)–(190, 140) in the window.
    for clipped in [true, false] {
        let h = if clipped {
            Headless::new(320.0, 200.0, || ui! { Clipped {} })
        } else {
            Headless::new(320.0, 200.0, || ui! { Overflowing {} })
        };
        let frame = CpuRenderer::new().render(&h.settle(), 320, 200, 1.0);
        dump(&frame, if clipped { "clipped" } else { "overflowing" });
        assert_eq!(h.rect_of("Go"), Some(Rect::new(70.0, 60.0, 120.0, 80.0)));
        assert_eq!(rgb(&frame, 95.0, 70.0, 1.0), RED);
        assert_eq!(h.ui().cursor_at(95.0, 70.0), serge::Cursor::Pointer);
        for (x, y) in [(150.0, 70.0), (95.0, 100.0)] {
            assert_eq!(rgb(&frame, x, y, 1.0) == RED, !clipped, "({x}, {y})");
            let cursor = if clipped {
                serge::Cursor::Default
            } else {
                serge::Cursor::Pointer
            };
            assert_eq!(h.ui().cursor_at(x, y), cursor, "({x}, {y})");
        }
    }
}

#[component]
pub fn NestedClips() -> Element {
    ui! {
        View { padding: 20px,
            View { width: 100px, height: 60px, overflow: Overflow::Hidden,
                Input { placeholder: "Type" }
                View { position: Position::Absolute, top: 10px, left: 30px, width: 200px, height: 30px, overflow: Overflow::Hidden,
                    View { position: Position::Absolute, top: 0px, left: 0px, width: 300px, height: 100px, background: Color::hex(0xd02020) }
                }
                Button { position: Position::Absolute, top: 40px, left: 50px,
                    width: 120px, height: 80px, background: Color::hex(0xd02020), text: "Go" }
            }
        }
    }
}

/// Clips nest: the inner box is clipped by its own bounds and the outer
/// box's, and the input's own clip does not end the outer one.
#[test]
fn nested_clips_intersect_and_survive_an_input() {
    let h = Headless::new(320.0, 200.0, || ui! { NestedClips {} });
    let frame = CpuRenderer::new().render(&h.settle(), 320, 200, 1.0);
    dump(&frame, "nested-clips");
    // Outer box (20, 20)–(120, 80); inner (50, 30)–(250, 60); the button
    // (70, 60)–(190, 140), painted after the input.
    for (x, y, red) in [
        (100.0, 45.0, true),
        (130.0, 45.0, false),
        (60.0, 70.0, false),
        (100.0, 70.0, true),
        (150.0, 70.0, false),
        (100.0, 100.0, false),
    ] {
        assert_eq!(rgb(&frame, x, y, 1.0) == RED, red, "({x}, {y})");
    }
    assert_eq!(h.ui().cursor_at(100.0, 70.0), serge::Cursor::Pointer);
    assert_eq!(h.ui().cursor_at(150.0, 70.0), serge::Cursor::Default);
}

#[path = "support/layout.rs"]
mod layout;

/// Taffy lays out wrapping, absolute and clipping views where the browser
/// does (`tests/web.rs`).
#[test]
fn wrapped_and_positioned_views_get_the_browser_boxes() {
    let h = Headless::new(layout::WIDTH, 300.0, || ui! { layout::Wrapped {} });
    let boxes: Vec<Rect> = h
        .ui()
        .widgets(Kind::View)
        .into_iter()
        .map(|(r, _)| r)
        .collect();
    assert_eq!(boxes, layout::BOXES);
}

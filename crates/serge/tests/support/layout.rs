//! One layout laid out by taffy on native targets (`tests/cpu.rs`) and by
//! the browser (`tests/web.rs`): both must give the boxes in [`BOXES`].

use serge::prelude::*;

/// The window (and container) width: a phone.
pub const WIDTH: f32 = 375.0;

/// A wrapping row of three cards, the first with an absolute badge, the
/// third clipping its content.
#[component]
pub fn Wrapped() -> Element {
    ui! {
        View { layout: Layout::Row, wrap: true, gap: 11px, padding: 5px,
            View { basis: 160px, grow: 1.0, height: 40px,
                View { position: Position::Absolute, top: 4px, right: 6px, width: 12px, height: 50% }
            }
            View { basis: 160px, grow: 1.0, height: 40px }
            View { basis: 160px, grow: 1.0, height: 40px, overflow: Overflow::Hidden }
        }
    }
}

/// The views in paint order, in window coordinates: 375 - 2 × 5 = 365
/// holds two 160px cards and the gap (each grows to 177); the third wraps
/// and takes the line. The badge sits at its insets inside the first card.
pub const BOXES: [Rect; 5] = [
    Rect::new(0.0, 0.0, 375.0, 101.0),
    Rect::new(5.0, 5.0, 177.0, 40.0),
    Rect::new(5.0 + 177.0 - 6.0 - 12.0, 5.0 + 4.0, 12.0, 20.0),
    Rect::new(193.0, 5.0, 177.0, 40.0),
    Rect::new(5.0, 56.0, 365.0, 40.0),
];

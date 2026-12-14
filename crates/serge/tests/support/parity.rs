//! One tree rendered by the server (`tests/ssr.rs`) and by the browser
//! (`tests/web.rs`): both must write the bytes of `fixtures/parity.html` in
//! every theme (`docs/03-adapters-and-pipeline.md` §1.1, 스타일 모델).

use hyve::prelude::*;
use serge::prelude::*;

/// A tint as an item: a path, baked into templates.
pub const TINT: StyleColor = ThemeColor::Primary.with_alpha(0.1);

/// Every built-in widget with theme colors, a tint, a fixed color, rem and
/// px lengths, literal, path and signal values.
#[component]
pub fn Parity() -> Element {
    let items = signal(3);
    ui! {
        Card { gap: 12px,
            Text { font_size: scale::TEXT_2XL, font_weight: 700, "Parity" }
            Text { color: ThemeColor::Muted, "Items: {items()}" }
            Text { background: self::TINT, color: Color::hex(0x102030), padding: 0.25rem, "Tinted & fixed" }
            Stack { layout: h_stack, gap: 8px, align: Align::Center,
                Button { text: "Save" }
                Button { text: "Off", disabled: true }
                Link { to: "/docs", "Docs" }
            }
            Input { value: "draft", placeholder: "Note" }
            Checkbox { checked: true, text: "Done" }
            Slider { range: 0.0..=10.0, value: 2.5 }
            ProgressBar { value: 0.25 }
            View { padding: 1.5rem, border_width: 1px, border_color: ThemeColor::Border, max_width: 100% }
        }
    }
}

/// `html` without the attributes only server rendering writes
/// (`data-serge-node`, which hydration removes).
pub fn without_server_marks(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(" data-serge-node=\"") {
        out.push_str(&rest[..i]);
        let after = &rest[i + " data-serge-node=\"".len()..];
        rest = &after[after.find('"').expect("closing quote") + 1..];
    }
    out.push_str(rest);
    out
}

//! Server rendering is the same in every theme: widgets carry their kind's
//! class and only the style properties `ui!` set, theme colors as CSS
//! variables. `fixtures/parity.html` is this output; the browser test
//! (`tests/web.rs`) checks the DOM against the same bytes. Run with
//! `SERGE_BLESS=1` to rewrite the fixture after an intended change.
#![cfg(not(target_arch = "wasm32"))]
#![allow(missing_docs)]

use hyve::Scope;
use serge::prelude::*;

#[path = "support/parity.rs"]
mod parity;

#[path = "support/content.rs"]
mod content;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/parity.html");
const CONTENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/content.html");

#[test]
fn server_html_is_theme_independent_and_matches_the_fixture() {
    let html = serge::ssr::render_element(&Scope::root(), || ui! { parity::Parity {} });
    // Theme roles are variables; there is no resolved theme color.
    assert!(html.contains("color: var(--serge-muted);"), "{html}");
    assert!(
        html.contains("background: color-mix(in srgb, var(--serge-primary) 10%, transparent);"),
        "{html}"
    );
    assert!(
        html.contains("border-color: var(--serge-border);"),
        "{html}"
    );
    for theme in [serge::Theme::LIGHT, serge::Theme::DARK] {
        for role in serge::ThemeColor::ALL {
            assert!(
                !html.contains(&theme.css_color(role)),
                "{role:?} resolved in {html}"
            );
        }
    }
    // Defaults are class rules: a widget without style properties has no
    // `style`.
    assert!(html.contains("<button class=\"serge-button\" type=\"button\" data-serge-node="));
    if std::env::var_os("SERGE_BLESS").is_some() {
        std::fs::write(FIXTURE, &html).unwrap();
    }
    // What hydration leaves: the server's marks go, everything else stays.
    let adopted = parity::without_server_marks(&html);
    assert!(!adopted.contains("data-serge-node"));
    assert_eq!(adopted.matches('<').count(), html.matches('<').count());
    let fixture = std::fs::read_to_string(FIXTURE).expect("fixture (run with SERGE_BLESS=1)");
    assert_eq!(
        html, fixture,
        "server HTML changed; rerun with SERGE_BLESS=1 if intended"
    );
}

/// The content widgets' HTML: the elements a reader, a crawler and a screen
/// reader expect, with no script. `tests/web.rs` checks the DOM against the
/// same bytes.
#[test]
fn content_widgets_are_semantic_html() {
    let html = serge::ssr::render_element(&Scope::root(), || ui! { content::Content {} });
    if std::env::var_os("SERGE_BLESS").is_some() {
        std::fs::write(CONTENT, &html).unwrap();
    }
    let fixture = std::fs::read_to_string(CONTENT).expect("fixture (run with SERGE_BLESS=1)");
    assert_eq!(
        html, fixture,
        "server HTML changed; rerun with SERGE_BLESS=1 if intended"
    );
}

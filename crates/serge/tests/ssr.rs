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

#[path = "support/document.rs"]
mod document;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/parity.html");
const CONTENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/content.html");
const PROSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/prose.html");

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

/// A page from Markdown: the same elements as widgets written by hand, and
/// highlighted code. `tests/web.rs` checks the DOM against the same bytes.
#[test]
fn a_document_is_semantic_html() {
    let html = serge::ssr::render_element(&Scope::root(), || ui! { document::Guide {} });
    if std::env::var_os("SERGE_BLESS").is_some() {
        std::fs::write(PROSE, &html).unwrap();
    }
    for part in [
        "&amp; read",
        r#"id="flags""#,
        r##"href="#flags""##,
        "<del",
        "<blockquote",
        "<hr",
        r#"class="language-rust""#,
        "serge-com",
        "println!",
    ] {
        assert!(html.contains(part), "missing {part} in {html}");
    }
    assert!(
        !html.contains("<hi>") && !html.contains("author only"),
        "{html}"
    );
    let fixture = std::fs::read_to_string(PROSE).expect("fixture (run with SERGE_BLESS=1)");
    assert_eq!(
        html, fixture,
        "server HTML changed; rerun with SERGE_BLESS=1 if intended"
    );
}

/// What is drawn but not as written is said once, and what is right is not
/// mentioned.
#[test]
fn a_page_that_is_not_as_written_warns() {
    let page = || {
        ui! {
            View { label: "Nameless", Text { "x" } }
            Paragraph { "a " List { ListItem { "b" } } }
            Table { TableRow { TableCell { "c" } } }
            Image { src: "/unknown.png", alt: "" }
            Heading { level: 9, "d" }
        }
    };
    let html = serge::ssr::render_element(&Scope::root(), page);
    assert!(html.contains("<h6") && !html.contains("Nameless"), "{html}");
    let _ = serge::ssr::render_element(&Scope::root(), page);
    let _ = serge::ssr::render_element(&Scope::root(), || ui! { content::Content {} });
    let warnings = serge_core::warnings();
    for part in [
        "the label `Nameless` of a `View`",
        "`List`",
        "`TableRow`",
        "`/unknown.png`",
        "a heading's level is 1 to 6, not 9",
    ] {
        let found = warnings.iter().filter(|w| w.contains(part)).count();
        assert_eq!(found, 1, "{part}: {warnings:#?}");
    }
    assert_eq!(warnings.len(), 5, "{warnings:#?}");
}

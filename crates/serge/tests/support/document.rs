//! Pages compiled from Markdown (`crates/serge-content/tests/site`, which
//! writes `document.in`), drawn by the server (`tests/ssr.rs`), the browser
//! (`tests/web.rs`) and natively (`tests/content.rs`).

use serge::content::Page;
use serge::prelude::*;

pub static PAGES: &[Page] = include!("document.in");

/// The page with every construct Markdown can have.
pub fn guide() -> &'static Page {
    PAGES.iter().find(|p| p.path == "/docs/guide").unwrap()
}

#[component]
pub fn Guide() -> Element {
    ui! { Document { page: guide() } }
}

/// One place in the source that draws any page.
#[component]
pub fn Document(page: &'static Page) -> Element {
    ui! { Prose { doc: page.body } }
}

//! A small site built with serge: pages, a document section, a
//! not-found page and fixed-address files in `public/`. The tests of the
//! web build and the static export build it (`apps/serge-cli/tests`).

use serge::prelude::*;

/// The home page.
#[component]
pub fn Home() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Text { "Serge site" }
            Link { to: "/docs", "Docs" }
            Link { to: "/about", "About" }
            Link { to: "https://example.com/", "Elsewhere" }
        }
    }
}

/// The documentation index.
#[component]
pub fn Docs() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Text { "Docs" }
            Link { to: "/", "Home" }
        }
    }
}

/// What the site is about.
#[component]
pub fn About() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Text { "About" }
            Link { to: "/", "Home" }
        }
    }
}

/// What any other address shows (`404.html` in the static export).
#[component]
pub fn NotFound() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Text { "This page is not here" }
            Link { to: "/", "Home" }
        }
    }
}

/// The site: its pages by route and the page for any other address.
pub fn app() -> SergeApp {
    SergeApp::new()
        .title("Serge site")
        .feature(
            feature()
                .route("/", Home)
                .route("/docs", Docs)
                .route("/about", About),
        )
        .not_found(NotFound)
}

/// The browser entry.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    app().run();
}

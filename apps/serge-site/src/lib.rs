//! A small site built with serge: static pages, a document section whose
//! paths the app lists, one hydrated page, a not-found page, a head per
//! page over the layout's defaults, and fixed-address files in `public/`. The tests of the web build and the
//! static export build it (`apps/serge-cli/tests/site.rs`).

use hyve::prelude::*;
use serge::prelude::*;

/// The documents under `/docs/{page}`: the paths the build renders.
pub const DOCS: [(&str, &str); 2] = [("install", "Install"), ("routing", "Routing")];

/// Text that only a `static` page shows: the wasm build must not carry it.
pub const STATIC_ONLY: &str = "Only in the static install guide";

/// The site's structured data, on the home page.
pub const JSON_LD: &str = r#"{"@context":"https://schema.org","@type":"WebSite","name":"Serge site","url":"https://site.serge.example/"}"#;

/// The home page.
#[component]
pub fn Home() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Head { json_ld: JSON_LD }
            Text { "Serge site" }
            Link { to: "/docs", "Docs" }
            Link { to: "/search", "Search" }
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
            Head { title: "Docs · Serge site", description: "How to build with serge." }
            Text { "Docs" }
            Link { to: "/docs/install", "Install" }
            Link { to: "/docs/routing", "Routing" }
            Link { to: "/", "Home" }
        }
    }
}

/// One document.
#[component]
pub fn Doc(page: Path<String>) -> Element {
    let title = DOCS
        .iter()
        .find(|(slug, _)| *slug == page.as_str())
        .map_or("Unknown", |(_, title)| *title);
    let body = if page.as_str() == "install" {
        STATIC_ONLY
    } else {
        "How routes work"
    };
    // The install guide was at `/install` before.
    let moved: Vec<String> = if page.as_str() == "install" {
        vec!["/install".into()]
    } else {
        Vec::new()
    };
    ui! {
        View { padding: 16px, gap: 8px,
            Head { title: format!("{title} · Serge site"), redirect_from: moved.clone() }
            Text { "{title}" }
            Text { "{body}" }
            Link { to: "/docs", "Docs" }
        }
    }
}

/// What the site is about.
#[component]
pub fn About() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Head { title: "About · Serge site", og_image: "/favicon.svg" }
            Text { "About" }
            Link { to: "/", "Home" }
        }
    }
}

/// The one interactive page: hydrated, so its wasm takes over the HTML.
#[component]
pub fn Search() -> Element {
    let query = signal(String::new());
    ui! {
        View { padding: 16px, gap: 8px,
            Head { title: "Search · Serge site" }
            Text { "Search the site" }
            Input { placeholder: "Search", value: query(), changed(q) => { query.set(q); } }
            Text { "Results for: {query()}" }
            Link { to: "/docs", "Docs" }
        }
    }
}

/// What any other address shows (`404.html` in the static export).
#[component]
pub fn NotFound() -> Element {
    ui! {
        View { padding: 16px, gap: 8px,
            Head { title: "Not found · Serge site" }
            Text { "This page is not here" }
            Link { to: "/", "Home" }
        }
    }
}

/// The head every page starts from; a page's own `Head` overrides it.
fn layout(screen: Element) -> Element {
    ui! {
        View {
            Head {
                title: "Serge site",
                description: "A small site built with serge.",
                icons: vec![Icon::new("/favicon.svg").media_type("image/svg+xml")],
                theme_color: "#0b0b0f",
                twitter_card: "summary",
            }
            {screen}
        }
    }
}

/// The site: its pages by route and the page for any other address.
pub fn app() -> SergeApp {
    SergeApp::new()
        .title("Serge site")
        .layout(layout)
        .feature(
            feature()
                .static_route("/", Home)
                .static_route("/docs", Docs)
                .static_route("/docs/{page}", Doc)
                .paths(|| DOCS.map(|(slug, _)| format!("/docs/{slug}")))
                .static_route("/about", About)
                .hydrate_route("/search", Search),
        )
        .static_not_found(NotFound)
}

// `hyve build` exports the pages from this library.
serge::exporter!(app);

/// The browser entry.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    app().run();
}

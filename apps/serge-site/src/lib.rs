//! A small site built with serge: static pages, a document section from
//! Markdown files (`content/`) and one page written in `ui!`, one hydrated
//! page that searches them, a not-found page, a head per page over the
//! layout's defaults, and fixed-address files in `public/`. The tests of the
//! web build and the static export build it
//! (`apps/serge-cli/tests/site.rs`).

use hyve::prelude::*;
use serge::content::{Page as Document, Status};
use serge::prelude::*;

mod search;
pub use search::Search;

/// The pages of `content/`, compiled by `build.rs`.
pub static PAGES: &[Document] = serge::content!();

/// The document written in `ui!`: its address and title.
const ROUTING: (&str, &str) = ("/docs/routing", "Routing");

/// The documents under `/docs`: the addresses the build renders, and their
/// titles.
fn documents() -> Vec<(&'static str, &'static str)> {
    let pages = PAGES.iter().map(|p| (p.path, p.title));
    pages.chain([ROUTING]).collect()
}

/// The site's structured data, on the home page.
pub const JSON_LD: &str = r#"{"@context":"https://schema.org","@type":"WebSite","name":"Serge site","url":"https://site.serge.example/"}"#;

/// The home page.
#[component]
pub fn Home() -> Element {
    ui! {
        Head { json_ld: JSON_LD }
        Heading { level: 1, "Serge site" }
        Paragraph { variant: TextVariant::Lead,
            "Pages of text, a document section and one page that searches."
        }
        List {
            ListItem { Link { to: "/docs/install", "Install serge" } }
            ListItem { "Read how " Link { to: "/docs/routing", "routes" } " work" }
            ListItem { "Look " Link { to: "https://example.com/", "elsewhere" } }
        }
    }
}

/// The documentation index.
#[component]
pub fn Docs() -> Element {
    ui! {
        Head { title: "Docs · Serge site", description: "How to build with serge." }
        Heading { level: 1, "Docs" }
        List {
            for doc in documents() { key: doc.0,
                ListItem { Link { to: doc.0, "{doc.1}" } }
            }
        }
    }
}

/// One document.
#[component]
pub fn Doc(page: Path<String>) -> Element {
    let path = format!("/docs/{}", page.as_str());
    match PAGES.iter().find(|p| p.path == path) {
        Some(page) => ui! { Guide { page: page } },
        None => ui! { RoutingGuide {} },
    }
}

/// A page of `content/`. What `data-pagefind-body` marks is what the search
/// index has: the title and the text, not the list of its parts.
#[component]
fn Guide(page: &'static Document) -> Element {
    let status = match page.status {
        Some(Status::Alpha) => "Alpha: it changes without notice.",
        Some(Status::Preview) => "Preview: usable, and still changing.",
        Some(Status::Stable) => "Stable",
        None => "",
    };
    ui! {
        Head {
            title: format!("{} · Serge site", page.title), description: page.description,
            redirect_from: page.redirect_from,
        }
        View { web::data_pagefind_body: "", gap: 16px,
            Heading { level: 1, "{page.title}" }
            View { web::data_pagefind_ignore: "", gap: 16px,
                if !status.is_empty() { Text { color: ThemeColor::Muted, "{status}" } }
                View { role: Role::Navigation, label: "On this page",
                    List {
                        for part in page.toc.iter().filter(|p| p.level == 2) { key: part.id,
                            ListItem { Link { to: format!("#{}", part.id), "{part.title}" } }
                        }
                    }
                }
            }
            Prose { doc: page.body }
        }
        if let Some(day) = page.updated { Text { color: ThemeColor::Muted, "Updated {day}" } }
    }
}

/// How each way to deliver a route behaves: a table wider than a phone.
const DELIVERY: [(&str, &str, &str); 3] = [
    (".static_route(\"/docs\", Docs)", "In the build", "None"),
    (
        ".hydrate_route(\"/search\", Search)",
        "In the build",
        "After the page shows",
    ),
    (".route(\"/editor\", Editor)", "In the browser", "First"),
];

/// Code in a constant needs no `{{`.
const EXAMPLE: &str = r#"feature()
    .static_route("/docs/{page}", Doc)
    .paths(|| PAGES.iter().map(|p| p.path.to_owned()))"#;

#[component]
fn RoutingGuide() -> Element {
    ui! {
        Head { title: "Routing · Serge site", og_image: web_asset!("img/card.png") }
        View { web::data_pagefind_body: "", gap: 16px,
        Heading { level: 1, "{ROUTING.1}" }
        Paragraph { variant: TextVariant::Lead, "How routes work" }
        Paragraph {
            "A route is a path and the component that draws it. A part in braces, like "
            Code { "{{page}}" } ", is an argument of the component."
        }
        Image {
            src: web_asset!("img/route.svg"), priority: true,
            alt: "The address /docs/routing matches the route /docs/{{page}}, which draws Doc.",
        }
        Heading { level: 2, anchor: "delivery", "Delivery" }
        Table { label: "How a route is delivered",
            TableHead { TableRow {
                TableCell { header: true, "Route" }
                TableCell { header: true, "Drawn" }
                TableCell { header: true, "Program" }
            } }
            TableBody {
                for row in DELIVERY { key: row.0,
                    TableRow {
                        TableCell { header: CellHeader::Row, Code { "{row.0}" } }
                        TableCell { "{row.1}" }
                        TableCell { "{row.2}" }
                    }
                }
            }
        }
        Heading { level: 2, anchor: "example", "Example" }
        CodeBlock { lang: "rust",
            code: EXAMPLE,
        }
        Disclosure { summary: "Where a page is not drawn",
            Paragraph { "An address that " Code { ".paths" } " does not list is the site's 404." }
        }
        }
    }
}

/// What the site is about.
#[component]
pub fn About() -> Element {
    ui! {
        Head { title: "About · Serge site", og_image: "/favicon.svg" }
        Heading { level: 1, "About" }
        Paragraph { "This site is the " Em { "fixture" } " of serge's static export." }
    }
}

/// What any other address shows (`404.html` in the static export).
#[component]
pub fn NotFound() -> Element {
    ui! {
        Head { title: "Not found · Serge site" }
        Heading { level: 1, "This page is not here" }
        Paragraph { "Start again from the " Link { to: "/", "first page" } "." }
    }
}

/// The head every page starts from, which a page's own `Head` overrides,
/// and the frame around every page.
fn layout(screen: Element) -> Element {
    ui! {
        Head {
            title: "Serge site",
            description: "A small site built with serge.",
            icons: vec![Icon::new("/favicon.svg").media_type("image/svg+xml")],
            theme_color: "#0b0b0f",
            twitter_card: "summary",
        }
        SkipLink { to: "#content", "Skip to content" }
        View { role: Role::Navigation, label: "Site",
            layout: Layout::Row, wrap: true, gap: 16px, padding: 16px,
            Link { to: "/", "Home" }
            Link { to: "/docs", "Docs" }
            Link { to: "/search", "Search" }
            Link { to: "/about", "About" }
        }
        View { role: Role::Main, web::id: "content", padding: 16px, gap: 16px, max_width: 720px,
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
                .paths(|| documents().into_iter().map(|(path, _)| path.to_owned()))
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

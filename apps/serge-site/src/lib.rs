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
            for doc in DOCS { key: doc.0,
                ListItem { Link { to: format!("/docs/{}", doc.0), "{doc.1}" } }
            }
        }
    }
}

/// One document.
#[component]
pub fn Doc(page: Path<String>) -> Element {
    let install = page.as_str() == "install";
    let title = DOCS
        .iter()
        .find(|(slug, _)| *slug == page.as_str())
        .map_or("Unknown", |(_, title)| *title);
    // The install guide was at `/install` before.
    let moved: Vec<String> = if install {
        vec!["/install".into()]
    } else {
        Vec::new()
    };
    ui! {
        Head { title: format!("{title} · Serge site"), redirect_from: moved.clone() }
        Heading { level: 1, "{title}" }
        if install { InstallGuide {} } else { RoutingGuide {} }
    }
}

#[component]
fn InstallGuide() -> Element {
    ui! {
        Paragraph { variant: TextVariant::Lead, "{STATIC_ONLY}" }
        List { ordered: true,
            ListItem { "Install the command."
                CodeBlock { lang: "sh", "cargo install hyve" }
            }
            ListItem { "Make a project and open it."
                CodeBlock { lang: "sh", "hyve new shop\ncd shop\nhyve dev" }
            }
        }
        Disclosure { summary: "On Linux",
            Paragraph { "A window needs " Code { "libxkbcommon" } "; the web needs nothing more." }
        }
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
    .paths(|| DOCS.map(|(slug, _)| format!("/docs/{slug}")))"#;

#[component]
fn RoutingGuide() -> Element {
    ui! {
        Head { og_image: web_asset!("img/card.png") }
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

/// The one interactive page: hydrated, so its wasm takes over the HTML.
#[component]
pub fn Search() -> Element {
    let query = signal(String::new());
    ui! {
        Head { title: "Search · Serge site", og_image: web_asset!("img/card.png") }
        Heading { level: 1, "Search the site" }
        Input { label: "Search", placeholder: "Search", value: query(), changed(q) => { query.set(q); } }
        Text { role: Role::Status, "Results for: {query()}" }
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

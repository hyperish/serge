//! A page of content widgets, rendered by the server (`tests/ssr.rs`), the
//! browser (`tests/web.rs`) and natively (`tests/content.rs`).

use hyve::prelude::*;
use serge::prelude::*;

/// Headings whose level comes from data: one place in the source, several
/// elements.
pub const SECTIONS: [(u8, &str); 3] = [(2, "Install"), (3, "On Linux"), (2, "Next")];

/// A section of a depth its caller chooses: the heading, the list and the
/// cell are other elements from one use to the next, inside one template.
#[component]
pub fn Section(level: u8, numbered: bool, head: Option<CellHeader>) -> Element {
    ui! {
        View { gap: 4px,
            Heading { level: level, "Section" }
            List { ordered: numbered, ListItem { "One" } }
            Table { TableBody { TableRow { TableCell { header: head, "Cell" } } } }
            Text { "After" }
        }
    }
}

#[component]
pub fn Content() -> Element {
    let port = signal(3000);
    let beta = signal(true);
    ui! {
        View { gap: 16px,
            SkipLink { to: "#content", "Skip to content" }
            View { role: Role::Navigation, label: "Site",
                Link { to: "/docs", "Docs" }
            }
            View { role: Role::Main, web::id: "content", gap: 16px,
                Heading { level: 1, anchor: "guide", "The " Code { "hyve" } " guide" }
                Paragraph { variant: TextVariant::Lead, "Build & run." }
                Paragraph { line_height: 1.8,
                    "Run " Code { "hyve dev" } ", open port " Strong { "{port()}" } " or read "
                    Link { to: "/docs/routing", "the " Em { "routing" } " guide" }
                    if beta() { Span { color: ThemeColor::Muted, " (beta)" } }
                    "."
                }
                for section in SECTIONS { key: section.1,
                    Heading { level: section.0, "{section.1}" }
                }
                Section { level: 2, numbered: false }
                Section { level: 4, numbered: true, head: CellHeader::Row }
                Section { level: 2, numbered: true }
                CodeBlock { lang: "rust", "fn main() {{\n    println!(\"<hi>\");\n}}" }
                List { ordered: true,
                    ListItem { "Install" }
                    ListItem { "Run " Code { "hyve dev" }
                        List { ListItem { Link { to: "/docs", "Docs" } } }
                    }
                }
                Image {
                    src: WebAsset::new("/shot.png").with_size(640, 360), alt: "The first screen",
                    fit: Fit::Cover, priority: true, width: 320px,
                }
                Image { src: WebAsset::new("/line.svg").with_size(20, 2), alt: "" }
                Table { label: "Flags",
                    TableHead { TableRow {
                        TableCell { header: true, "Flag" }
                        TableCell { header: true, "Meaning" }
                    } }
                    TableBody {
                        for flag in ["--port", "--open"] { key: *flag,
                            TableRow {
                                TableCell { header: CellHeader::Row, "{flag}" }
                                TableCell { "Sets " Code { "{flag}" } }
                            }
                        }
                    }
                }
                Disclosure { summary: "Other platforms",
                    Paragraph { "Linux and Windows." }
                }
                Disclosure { summary: "Open one", open: true, Text { variant: TextVariant::Caption, "Shown" } }
            }
            Text { role: Role::Status, "Saved" }
        }
    }
}

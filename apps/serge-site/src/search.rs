//! The search page, the site's only page with a program. The static export
//! puts a Pagefind index of the documents under `/pagefind/`
//! (`docs/03-adapters-and-pipeline.md` §3.6); this page asks it in the
//! browser, and nothing of it is loaded before the first search.

use hyve::prelude::*;
use serge::prelude::*;

/// A page that has the words.
#[derive(Clone, PartialEq, Debug)]
struct Hit {
    url: String,
    title: String,
    /// A piece of its text; the words that were searched for are marked.
    excerpt: Vec<(bool, String)>,
}

#[derive(Clone, PartialEq, Debug)]
// Only the browser asks.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum Results {
    /// Nothing is asked.
    None,
    /// The words an answer is for, and the pages that have them.
    Found(String, Vec<Hit>),
    /// The index could not be loaded: a development server has none.
    NoIndex,
}

/// What the page says of `results`.
fn status(results: &Results) -> String {
    match results {
        Results::None => "Type a word to search the documents.".into(),
        Results::Found(words, hits) => match hits.len() {
            0 => format!("No page has “{words}”."),
            1 => format!("1 page for “{words}”"),
            n => format!("{n} pages for “{words}”"),
        },
        Results::NoIndex => {
            "The search index is not here. `hyve build` writes it with the static site.".into()
        }
    }
}

/// Search over the site's documents.
#[component]
pub fn Search() -> Element {
    let query = signal(String::new());
    let results = signal(Results::None);
    let hits = move || match results() {
        Results::Found(_, hits) => hits,
        _ => Vec::new(),
    };
    ui! {
        Head { title: "Search · Serge site", og_image: web_asset!("img/card.png") }
        Heading { level: 1, "Search the site" }
        Paragraph { web::class: "serge-no-script",
            "Searching needs JavaScript. " Link { to: "/sitemap.xml", "The sitemap" } " lists every page."
        }
        View { web::class: "serge-script-only", gap: 16px,
            Input { label: "Search", placeholder: "Search", value: query(),
                changed(words) => {
                    query.set(words.clone());
                    ask(words, move |found| results.set(found));
                }
            }
            Text { role: Role::Status, "{status(&results())}" }
            List {
                for hit in hits() { key: hit.url.clone(),
                    ListItem {
                        Link { to: hit.url.clone(), "{hit.title}" }
                        Paragraph { color: ThemeColor::Muted,
                            for part in hit.excerpt.clone().into_iter().enumerate() { key: part.0,
                                if part.1.0 { Strong { "{part.1.1}" } } else { Span { "{part.1.1}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Asks the index for `words` and gives `done` the answer, unless a newer
/// question takes its place first.
#[cfg(target_arch = "wasm32")]
fn ask(words: String, done: impl FnOnce(Results) + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(results) = glue::ask(&words).await {
            done(results);
        }
    });
}

/// The build draws the page and never types in it.
#[cfg(not(target_arch = "wasm32"))]
fn ask(_: String, _: impl FnOnce(Results) + 'static) {}

#[cfg(target_arch = "wasm32")]
mod glue {
    use super::{Hit, Results};
    use wasm_bindgen::prelude::*;

    // A hit is one string: its address, its title and its excerpt, which
    // starts outside a mark and goes in or out of one at each separator.
    #[wasm_bindgen(inline_js = r#"
let index;
async function load() {
  const at = "/pagefind/pagefind.js";
  const pagefind = await import(at);
  await pagefind.init();
  return pagefind;
}
export async function search(words) {
  index ??= load();
  let pagefind;
  try { pagefind = await index; } catch (e) { index = undefined; throw e; }
  const found = await pagefind.debouncedSearch(words, {}, 200);
  if (found === null) return null;
  const pages = await Promise.all(found.results.slice(0, 10).map(r => r.data()));
  return pages.map(page => {
    const parts = [""];
    const html = new DOMParser().parseFromString(page.excerpt, "text/html");
    for (const node of html.body.childNodes) {
      if (node.nodeName === "MARK") parts.push(node.textContent, "");
      else parts[parts.length - 1] += node.textContent;
    }
    const url = page.url.replace(/(\/index)?\.html$/, "") || "/";
    return [url, page.meta.title ?? url, ...parts].join("\u001f");
  });
}
"#)]
    extern "C" {
        #[wasm_bindgen(catch)]
        async fn search(words: &str) -> Result<JsValue, JsValue>;
    }

    /// The index's answer, or `None` when a newer question replaced this.
    pub(super) async fn ask(words: &str) -> Option<Results> {
        let Ok(found) = search(words).await else {
            return Some(Results::NoIndex);
        };
        if found.is_null() {
            return None;
        }
        if words.trim().is_empty() {
            return Some(Results::None);
        }
        let hits = js_sys::Array::from(&found)
            .iter()
            .filter_map(|hit| hit.as_string())
            .filter_map(|hit| {
                let mut parts = hit.split('\u{1f}').map(str::to_owned);
                let (url, title) = (parts.next()?, parts.next()?);
                let excerpt = parts
                    .enumerate()
                    .map(|(i, text)| (i % 2 == 1, text))
                    .filter(|(_, text)| !text.is_empty())
                    .collect();
                Some(Hit {
                    url,
                    title,
                    excerpt,
                })
            })
            .collect();
        Some(Results::Found(words.to_owned(), hits))
    }
}

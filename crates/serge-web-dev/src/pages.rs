//! The HTML documents of a build, made from the app shell
//! (`docs/03-adapters-and-pipeline.md` §3.2, §3.4): a `static` page has no
//! module script, a `hydrate` page keeps it and is marked prerendered, and
//! both get the page's title and head. Every document links `serge.css`
//! from the shell ([`link_stylesheet`]), so a `static` page has the same
//! styles and follows the OS theme without wasm. A production build writes
//! them ([`crate::production`]), the dev server answers with them
//! ([`crate::dev`]).

use std::collections::BTreeMap;

use serge_core::css::STYLESHEET_ID;
use serge_router::Delivery;
use serge_web_ssr::escape_html;
use serge_web_ssr::export::{ExportPage, ExportResult, ExportRoute};

use crate::Error;

const ROOT: &str = "<div id=\"serge-root\"></div>";

/// The id of the data block that lists the paths of parameterised
/// `hydrate` routes for the client router.
pub(crate) const LISTED_ID: &str = "serge-listed";

/// How an address of the app is answered.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Served {
    /// With the app shell: the browser draws the route (`csr`).
    Shell,
    /// The host renders the route at request time (Cargo `ssr`).
    Ssr,
    /// With the document of an exported path.
    Document(String),
}

/// What an app's answer to export v2 becomes.
#[derive(Debug)]
pub(crate) struct Documents {
    /// The shell the documents are made from: linking `serge.css` when the
    /// app gave one.
    pub shell: String,
    /// The shell a `csr` route is answered with, which also says which
    /// paths are listed.
    pub app_shell: String,
    /// The patterns drawn by the browser or rendered by the host, and each
    /// exported path, in matching order.
    pub routes: Vec<(String, Served)>,
    /// The not-found page (a static site's `404.html`).
    pub not_found: Option<String>,
}

/// The documents of `result`, made from `shell`; `stylesheet` is the URL of
/// the app's `serge.css`.
pub(crate) fn documents(
    shell: &str,
    result: &ExportResult,
    stylesheet: Option<&str>,
) -> Result<Documents, Error> {
    // Every page links the app's `serge.css`, so it has its theme and widget
    // styles before any script runs, and a `static` page has them with none
    // (docs/03-adapters-and-pipeline.md §1.1).
    let shell = match stylesheet {
        Some(url) => link_stylesheet(shell, url),
        None => shell.to_owned(),
    };
    let listed = listed_block(&result.routes);
    let listed = listed.as_deref();
    let mut routes = Vec::new();
    for route in &result.routes {
        if route.ssr {
            routes.push((route.pattern.clone(), Served::Ssr));
            continue;
        }
        if route.delivery == Delivery::Csr {
            routes.push((route.pattern.clone(), Served::Shell));
            continue;
        }
        if route.guarded {
            return Err(Error::new(format!(
                "cannot generate protected route {} as static HTML",
                route.pattern
            )));
        }
        for path in &route.paths {
            let page = result
                .pages
                .iter()
                .find(|p| p.path.as_deref() == Some(path))
                .ok_or_else(|| Error::new(format!("the app exported no page for {path}")))?;
            let html = document(&shell, page, route.delivery, listed)?;
            routes.push((path.clone(), Served::Document(html)));
        }
    }
    // Hydrated unless the app made it static: the client draws the same
    // not-found screen at any unknown address.
    let delivery = match result.not_found {
        Delivery::Static => Delivery::Static,
        _ => Delivery::Hydrate,
    };
    let not_found = result
        .pages
        .iter()
        .find(|p| p.path.is_none())
        .map(|page| document(&shell, page, delivery, listed))
        .transpose()?;
    Ok(Documents {
        app_shell: app_shell(&shell, listed),
        shell,
        routes,
        not_found,
    })
}

/// The app's `index.html` as every page needs it. `color-scheme` lets the
/// browser paint the OS's light or dark canvas before `serge.css` arrives.
/// With `own_icon`, `public/favicon.ico` answers the browser, so no page
/// needs the shell's empty icon (§3.4).
pub(crate) fn prepare_shell(index: &str, own_icon: bool) -> Result<String, Error> {
    if !index.contains("</head>") {
        return Err(Error::new("index.html needs a head element"));
    }
    let shell = if index.contains("name=\"color-scheme\"") {
        index.to_owned()
    } else {
        insert_head(
            index,
            "<meta name=\"color-scheme\" content=\"light dark\">\n",
        )
    };
    Ok(if own_icon {
        drop_empty_icon(&shell)
    } else {
        shell
    })
}

/// The document for `page` delivered as `delivery`. `listed` is the data
/// block of [`listed_block`], for pages that load the app.
fn document(
    shell: &str,
    page: &ExportPage,
    delivery: Delivery,
    listed: Option<&str>,
) -> Result<String, Error> {
    let mut html = set_title(shell, &page.title);
    if page.icon {
        html = drop_empty_icon(&html);
    }
    if !page.head.is_empty() {
        html = insert_head(&html, &page.head);
    }
    if delivery == Delivery::Static {
        html = strip_module_scripts(&html);
        fill_root(&html, &page.html, false)
    } else {
        if let Some(listed) = listed {
            html = insert_head(&html, listed);
        }
        fill_root(&html, &page.html, true)
    }
}

/// The shell linking the app's `serge.css` at `url`. The runtime injects
/// no copy into a page that has it (`serge-web-dom`).
fn link_stylesheet(shell: &str, url: &str) -> String {
    insert_head(
        shell,
        &format!(
            "<link rel=\"stylesheet\" id=\"{STYLESHEET_ID}\" href=\"{}\">\n",
            escape_html(url)
        ),
    )
}

/// The app shell for `csr` routes, with the listed paths if any.
fn app_shell(shell: &str, listed: Option<&str>) -> String {
    match listed {
        Some(listed) => insert_head(shell, listed),
        None => shell.to_owned(),
    }
}

/// `<script type="application/json" id="serge-listed">` with the listed
/// paths of each `hydrate` pattern with parameters (`{"/docs/{p}":
/// ["/docs/a"]}`), or `None` when there is none. Every `<` is written as
/// `\u003c` so the block cannot end early.
fn listed_block(routes: &[ExportRoute]) -> Option<String> {
    let listed: BTreeMap<&str, &[String]> = routes
        .iter()
        .filter(|r| r.delivery == Delivery::Hydrate && !r.ssr && r.pattern.contains('{'))
        .map(|r| (r.pattern.as_str(), r.paths.as_slice()))
        .collect();
    if listed.is_empty() {
        return None;
    }
    let json = serde_json::to_string(&listed)
        .expect("strings serialize")
        .replace('<', "\\u003c");
    Some(format!(
        "<script type=\"application/json\" id=\"{LISTED_ID}\">{json}</script>\n"
    ))
}

/// The shell with `title` as its `<title>` (added to the head when the
/// shell has none).
pub(crate) fn set_title(shell: &str, title: &str) -> String {
    let tag = format!("<title>{}</title>", escape_html(title));
    if let Some(start) = shell.find("<title>")
        && let Some(len) = shell[start..].find("</title>")
    {
        let mut out = shell.to_owned();
        out.replace_range(start..start + len + "</title>".len(), &tag);
        return out;
    }
    insert_head(shell, &format!("{tag}\n"))
}

/// The default shell's empty icon link, which stops the browser asking for
/// `/favicon.ico` (and logging its 404) when the app has no icon.
pub(crate) const EMPTY_ICON: &str = "<link rel=\"icon\" href=\"data:,\">";

/// The shell without [`EMPTY_ICON`]: the page links an icon of its own, or
/// `public/favicon.ico` answers the browser (§3.4).
pub(crate) fn drop_empty_icon(shell: &str) -> String {
    match shell.find(EMPTY_ICON) {
        Some(at) => {
            let end = at + EMPTY_ICON.len();
            let end = if shell[end..].starts_with('\n') {
                end + 1
            } else {
                end
            };
            format!("{}{}", &shell[..at], &shell[end..])
        }
        None => shell.to_owned(),
    }
}

/// `tags` inserted before `</head>`.
pub(crate) fn insert_head(shell: &str, tags: &str) -> String {
    shell.replacen("</head>", &format!("{tags}</head>"), 1)
}

/// The shell without its module scripts (`<script type="module" ..>..</script>`):
/// a `static` page loads no wasm.
pub(crate) fn strip_module_scripts(shell: &str) -> String {
    let mut out = String::with_capacity(shell.len());
    let mut rest = shell;
    while let Some(start) = rest.find("<script") {
        let open_end = rest[start..].find('>').map(|i| start + i + 1);
        let Some(open_end) = open_end else { break };
        let open = &rest[start..open_end];
        let close = rest[open_end..]
            .find("</script>")
            .map(|i| open_end + i + "</script>".len());
        match close {
            Some(close) if is_module(open) => {
                out.push_str(rest[..start].trim_end_matches([' ', '\t']));
                rest = rest[close..].strip_prefix('\n').unwrap_or(&rest[close..]);
            }
            Some(close) => {
                out.push_str(&rest[..close]);
                rest = &rest[close..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

fn is_module(open_tag: &str) -> bool {
    let lower = open_tag.to_ascii_lowercase();
    lower.contains("type=\"module\"")
        || lower.contains("type='module'")
        || lower.contains("type=module")
}

/// The shell with `inner` in its empty `#serge-root`.
pub(crate) fn fill_root(shell: &str, inner: &str, prerendered: bool) -> Result<String, Error> {
    if !shell.contains(ROOT) {
        return Err(Error::new(
            "the app shell (index.html) needs an empty serge-root div for its pages",
        ));
    }
    let root = if prerendered {
        format!("<div id=\"serge-root\" data-serge-prerendered>{inner}</div>")
    } else {
        format!("<div id=\"serge-root\">{inner}</div>")
    };
    Ok(shell.replacen(ROOT, &root, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHELL: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n<title>pkg</title>\n</head>\n<body>\n<div id=\"serge-root\"></div>\n<script type=\"module\" src=\"/assets/abc/serge-bootstrap-0.mjs\"></script>\n<script type=\"application/ld+json\">{}</script>\n</body>\n</html>\n";

    fn page(title: &str, html: &str) -> ExportPage {
        ExportPage {
            path: Some("/".into()),
            status: 200,
            title: title.into(),
            html: html.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_page_with_its_own_icon_loses_the_empty_one() {
        let shell = SHELL.replace("</head>", &format!("{EMPTY_ICON}\n</head>"));
        let mut p = page("Docs", "");
        p.head = "<link rel=\"icon\" href=\"/favicon.svg\">\n".into();
        let plain = document(&shell, &page("Docs", ""), Delivery::Static, None).unwrap();
        assert!(plain.contains(EMPTY_ICON), "{plain}");
        p.icon = true;
        let own = document(&shell, &p, Delivery::Static, None).unwrap();
        assert!(!own.contains(EMPTY_ICON), "{own}");
        assert!(
            own.contains("<link rel=\"icon\" href=\"/favicon.svg\">\n</head>"),
            "{own}"
        );
        assert_eq!(drop_empty_icon(SHELL), SHELL);
    }

    #[test]
    fn static_pages_have_no_module_script_and_hydrate_pages_keep_it() {
        let p = page("A <b> & c", "<p>hi</p>");
        let shell = link_stylesheet(SHELL, "/assets/123/serge.css");
        let link =
            "<link rel=\"stylesheet\" id=\"serge-style\" href=\"/assets/123/serge.css\">\n</head>";
        assert!(shell.contains(link), "{shell}");
        let s = document(&shell, &p, Delivery::Static, Some("<listed>")).unwrap();
        assert!(!s.contains("type=\"module\""), "{s}");
        assert!(
            !s.contains("<listed>") && !s.contains("data-serge-prerendered"),
            "{s}"
        );
        assert!(
            s.contains("<script type=\"application/ld+json\">{}</script>"),
            "{s}"
        );
        assert!(
            s.contains("<title>A &lt;b&gt; &amp; c</title>") && !s.contains("<title>pkg"),
            "{s}"
        );
        assert!(s.contains("<div id=\"serge-root\"><p>hi</p></div>"), "{s}");
        // Both keep the shell's link to `serge.css`.
        assert!(s.contains(link), "{s}");
        let h = document(&shell, &p, Delivery::Hydrate, Some("<listed>")).unwrap();
        assert!(
            h.contains("serge-bootstrap-0.mjs") && h.contains("<listed></head>"),
            "{h}"
        );
        assert!(h.contains("data-serge-prerendered><p>hi</p>"), "{h}");
        assert!(h.contains("id=\"serge-style\""), "{h}");
    }

    #[test]
    fn a_shell_without_a_title_gets_one() {
        let s = set_title("<head></head>", "T");
        assert_eq!(s, "<head><title>T</title>\n</head>");
    }

    #[test]
    fn only_parameterised_hydrate_routes_are_listed() {
        let r = |pattern: &str, delivery, ssr, paths: &[&str]| ExportRoute {
            pattern: pattern.into(),
            guarded: false,
            delivery,
            ssr,
            paths: paths.iter().map(|p| p.to_string()).collect(),
        };
        assert_eq!(
            listed_block(&[r("/search", Delivery::Hydrate, false, &["/search"])]),
            None
        );
        let block = listed_block(&[
            r("/docs/{p}", Delivery::Static, false, &["/docs/a"]),
            r("/p/{id}", Delivery::Hydrate, true, &[]),
            r("/t/{tag}", Delivery::Hydrate, false, &["/t/</script>"]),
        ])
        .unwrap();
        assert_eq!(
            block,
            "<script type=\"application/json\" id=\"serge-listed\">{\"/t/{tag}\":[\"/t/\\u003c/script>\"]}</script>\n"
        );
    }
}

//! The static export adapter (`docs/03-adapters-and-pipeline.md` §3.6): a
//! verified bundle and its export v2 result written as a folder that a
//! plain static host serves as it is (Cloudflare Pages first: `_headers`
//! and `_redirects` are its formats). The bundle contract does not change.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use serge_router::Delivery;
use serge_web_ssr::export::ExportResult;
use serge_web_ssr::{CONTENT_SECURITY_POLICY, SergeRoute, VerifiedBundle};

use crate::{Error, Site};

/// The first line of the `_headers` this adapter writes. A folder is
/// replaced only when it is empty or has it, so `--site-out` never deletes
/// someone else's files.
pub(crate) const MARKER: &str = "# Written by hyve-serge build: a serge static export";

/// How many `_headers` rules and `_redirects` lines Cloudflare Pages reads.
const MAX_HEADER_RULES: usize = 100;
const MAX_REDIRECTS: usize = 2_000;

/// Where the search index goes in the site.
const SEARCH_DIR: &str = "pagefind";

fn failed(e: impl std::fmt::Display) -> Error {
    Error::new(format!("writing the static site: {e}"))
}

/// What the static export is made from.
pub(crate) struct Input<'a> {
    /// The app.
    pub package: &'a str,
    /// Its `site` table.
    pub site: &'a Site,
    /// The bundle, verified.
    pub bundle: &'a VerifiedBundle,
    /// The export v2 result the bundle was built from.
    pub result: &'a ExportResult,
    /// The not-found page's document (`404.html`).
    pub not_found: &'a str,
    /// The app's `public/` files.
    pub public: &'a BTreeMap<String, Vec<u8>>,
}

/// The files of the static site by relative path.
pub(crate) fn files(input: &Input<'_>) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    refuse(input)?;
    let trailing = input.site.trailing_slash;
    let mut out = BTreeMap::new();
    let mut put = |name: String, bytes: Vec<u8>| -> Result<(), Error> {
        if out.insert(name.clone(), bytes).is_some() {
            return Err(failed(format!("two files would be written at `{name}`")));
        }
        Ok(())
    };
    for route in &input.bundle.manifest.routes {
        let (path, file) = match route {
            SergeRoute::Ssg { pattern, file } | SergeRoute::Csr { pattern, file } => {
                (pattern, file)
            }
            SergeRoute::Ssr { pattern } => {
                return Err(failed(format!("`{pattern}` is rendered at request time")));
            }
        };
        let name = route_file(path, trailing).map_err(failed)?;
        put(name, input.bundle.pages[file].to_vec())?;
    }
    for asset in &input.bundle.manifest.assets {
        put(asset.file.clone(), input.bundle.assets[&asset.url].to_vec())?;
    }
    put("404.html".into(), input.not_found.as_bytes().to_vec())?;
    for (name, bytes) in input.public {
        put(name.clone(), bytes.clone())?;
    }
    let origin = &input.site.origin;
    put("sitemap.xml".into(), sitemap(input.result).into_bytes())?;
    if !input.public.contains_key("robots.txt") {
        put(
            "robots.txt".into(),
            format!("User-agent: *\nAllow: /\n\nSitemap: {origin}/sitemap.xml\n").into_bytes(),
        )?;
    }
    put(
        "_redirects".into(),
        redirects(input.result, trailing)?.into_bytes(),
    )?;
    put("_headers".into(), headers(input.package)?.into_bytes())?;
    if input.site.search {
        for name in out.keys() {
            if name == "pagefind.html" || name.starts_with(&format!("{SEARCH_DIR}/")) {
                return Err(failed(format!(
                    "`{name}` is at `/{SEARCH_DIR}`, where the search index goes; give the page or the public file another address"
                )));
            }
        }
        if !crate::links::marks_a_body(&out) {
            return Err(failed("`search` is on, but no page says what to index").hint(
                "mark the widget with the document: `Prose { doc: page.body, web::data_pagefind_body: \"\" }`",
            ));
        }
    }
    let mut drawn_later = BTreeSet::new();
    if input.result.not_found == Delivery::Csr {
        drawn_later.insert("404.html".to_owned());
    }
    for route in &input.result.routes {
        if route.delivery == Delivery::Csr {
            drawn_later.insert(route_file(&route.pattern, trailing).map_err(failed)?);
        }
    }
    crate::links::check(&crate::links::Check {
        site: input.site,
        files: &out,
        redirects: input
            .result
            .pages
            .iter()
            .filter_map(|p| p.path.as_ref().map(|to| (to, &p.redirect_from)))
            .flat_map(|(to, from)| {
                from.iter()
                    .map(|from| (from.clone(), url_path(to, trailing)))
            })
            .collect(),
        drawn_later,
    })?;
    Ok(out)
}

/// Writes the search index of the site in `dir` with the `pagefind`
/// program, whose version [`crate::tools`] checked.
pub(crate) fn index(program: &Path, dir: &Path) -> Result<(), Error> {
    let out = Command::new(program)
        .arg("--site")
        .arg(dir)
        .args(["--output-subdir", SEARCH_DIR])
        // Its settings are these, not those of a file or a variable that
        // happens to be here.
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| failed(format!("running {}: {e}", program.display())))?;
    if !out.status.success() || !dir.join(SEARCH_DIR).join("pagefind.js").is_file() {
        return Err(failed(format!(
            "Pagefind could not index the site:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )));
    }
    Ok(())
}

/// What a static host cannot serve (§3.6 "거절하는 라우트"): it renders
/// nothing at request time and checks no permission before sending HTML.
fn refuse(input: &Input<'_>) -> Result<(), Error> {
    let mut why = Vec::new();
    for r in &input.result.routes {
        if r.ssr {
            why.push(format!(
                "`{}` is rendered at request time (ssr); a static host has no server",
                r.pattern
            ));
        } else if r.guarded {
            why.push(format!(
                "`{}` has a guard; a static host cannot check it before sending the page",
                r.pattern
            ));
        } else if r.delivery == Delivery::Csr && r.pattern.contains('{') {
            why.push(format!(
                "`{}` is drawn in the browser and has parameters, so it has no file; list its paths with `.hydrate_route(..).paths(..)`",
                r.pattern
            ));
        }
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(failed(format!(
            "`{}` has routes a static host cannot serve:\n  - {}",
            input.package,
            why.join("\n  - ")
        )))
    }
}

/// A path's characters in a URL that is also a file name on every host.
fn plain_segment(s: &str) -> bool {
    !s.is_empty()
        && !matches!(s, "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

/// The file a route path is served from: `index.html` for `/`; else
/// `docs/x.html`, or `docs/x/index.html` in the trailing-slash layout.
pub(crate) fn route_file(path: &str, trailing: bool) -> Result<String, String> {
    if path == "/" {
        return Ok("index.html".into());
    }
    let rel = path.strip_prefix('/').unwrap_or(path);
    let segments: Vec<&str> = rel.split('/').collect();
    if !segments.iter().all(|s| plain_segment(s)) {
        return Err(format!(
            "`{path}` cannot be a file of a static site: use ASCII letters, digits and `-._~` in each part of a path"
        ));
    }
    if segments.last().is_some_and(|s| s.contains('.')) {
        return Err(format!(
            "`{path}` ends in a file extension; a route's page is HTML (put other files in public/)"
        ));
    }
    Ok(if trailing {
        format!("{rel}/index.html")
    } else {
        format!("{rel}.html")
    })
}

/// A route path as the site links it: `/docs`, or `/docs/` in the
/// trailing-slash layout.
fn url_path(path: &str, trailing: bool) -> String {
    if trailing && path != "/" {
        format!("{path}/")
    } else {
        path.to_owned()
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The canonical URL of every page that may be indexed.
fn sitemap(result: &ExportResult) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for page in &result.pages {
        if let (Some(_), Some(canonical), false) = (&page.path, &page.canonical, page.noindex) {
            out.push_str(&format!(
                "  <url><loc>{}</loc></url>\n",
                xml_escape(canonical)
            ));
        }
    }
    out.push_str("</urlset>\n");
    out
}

/// `_redirects`: each page's old paths, 301 to the page.
fn redirects(result: &ExportResult, trailing: bool) -> Result<String, Error> {
    let pages: BTreeSet<String> = result
        .pages
        .iter()
        .filter_map(|p| p.path.clone())
        .flat_map(|p| [url_path(&p, true), p])
        .collect();
    let mut seen = BTreeMap::<&str, &str>::new();
    let mut out = String::new();
    for page in &result.pages {
        let Some(to) = &page.path else { continue };
        for from in &page.redirect_from {
            let plain = from
                .strip_prefix('/')
                .is_some_and(|rest| rest.split('/').all(|s| s.is_empty() || plain_segment(s)));
            if !plain || from == "/" {
                return Err(failed(format!(
                    "`{to}` redirects from `{from}`, which is not a plain path (`/old/page`)"
                )));
            }
            if pages.contains(from) {
                return Err(failed(format!(
                    "`{to}` redirects from `{from}`, which is a page of the site; the redirect would hide it"
                )));
            }
            if let Some(other) = seen.insert(from, to) {
                return Err(failed(format!(
                    "`{from}` redirects to both `{other}` and `{to}`"
                )));
            }
            out.push_str(&format!("{from} {} 301\n", url_path(to, trailing)));
        }
    }
    if seen.len() > MAX_REDIRECTS {
        return Err(failed(format!(
            "{} redirects; a static host reads at most {MAX_REDIRECTS}",
            seen.len()
        )));
    }
    Ok(out)
}

/// `_headers` (§3.6): HTML and other files revalidate (`no-cache`), hashed
/// assets are immutable, every response has the CSP, and `*.pages.dev`
/// hosts (production and preview) say `noindex`. A later rule's `!` removes
/// what an earlier rule set; repeated headers would otherwise be joined.
fn headers(package: &str) -> Result<String, Error> {
    let rules = [
        (
            "/*",
            vec![
                "Cache-Control: no-cache".to_owned(),
                format!("Content-Security-Policy: {CONTENT_SECURITY_POLICY}"),
            ],
        ),
        (
            "/assets/*",
            vec![
                "! Cache-Control".to_owned(),
                "Cache-Control: public, max-age=31536000, immutable".to_owned(),
            ],
        ),
        (
            "https://:project.pages.dev/*",
            vec!["X-Robots-Tag: noindex".to_owned()],
        ),
        (
            "https://:version.:project.pages.dev/*",
            vec!["X-Robots-Tag: noindex".to_owned()],
        ),
    ];
    if rules.len() > MAX_HEADER_RULES {
        return Err(failed("too many _headers rules"));
    }
    let mut out = format!("{MARKER} of `{package}`; every build replaces it.\n");
    for (path, lines) in rules {
        out.push_str(path);
        out.push('\n');
        for line in lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
    }
    Ok(out)
}

/// Writes `files` as the folder `out`, replacing what a previous export
/// wrote there. Built next to it, given to `finish` to add to, and swapped
/// in, so a failed export leaves the old folder. Files are `0644` and
/// folders `0755` on Unix, readable by a server running as another user.
pub(crate) fn write(
    out: &Path,
    files: &BTreeMap<String, Vec<u8>>,
    finish: impl FnOnce(&Path) -> Result<(), Error>,
) -> Result<(), Error> {
    if out.exists() {
        let empty = fs::read_dir(out).map_err(failed)?.next().is_none();
        let ours = fs::read_to_string(out.join("_headers")).is_ok_and(|h| h.starts_with(MARKER));
        if !empty && !ours {
            return Err(failed(format!(
                "{} exists and is not a static site this tool wrote; choose another folder",
                out.display()
            )));
        }
    }
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(failed)?;
    let fresh = tempfile::Builder::new()
        .prefix(".serge-site-")
        .tempdir_in(parent)
        .map_err(failed)?;
    for (name, bytes) in files {
        let path = fresh.path().join(name);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(failed)?;
        }
        fs::write(&path, bytes).map_err(failed)?;
    }
    finish(fresh.path())?;
    #[cfg(unix)]
    readable(fresh.path()).map_err(failed)?;
    let fresh = fresh.keep();
    let old = tempfile::Builder::new()
        .prefix(".serge-site-old-")
        .tempdir_in(parent)
        .map_err(failed)?;
    let old_path = old.path().join("site");
    if out.exists() {
        fs::rename(out, &old_path).map_err(failed)?;
    }
    if let Err(e) = fs::rename(&fresh, out) {
        let _ = fs::remove_dir_all(&fresh);
        if old_path.exists() {
            let _ = fs::rename(&old_path, out);
        }
        return Err(failed(e));
    }
    drop(old);
    Ok(())
}

/// Sets the modes of `dir` and everything in it.
#[cfg(unix)]
fn readable(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755))?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            readable(&entry.path())?;
        } else {
            fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o644))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serge_web_ssr::export::{ExportPage, ExportRoute};

    fn page(path: Option<&str>, redirect_from: &[&str]) -> ExportPage {
        ExportPage {
            path: path.map(str::to_owned),
            status: if path.is_some() { 200 } else { 404 },
            canonical: path.map(|p| format!("https://a.co{}", if p == "/" { "/" } else { p })),
            noindex: path.is_none(),
            redirect_from: redirect_from.iter().map(|s| (*s).to_owned()).collect(),
            ..ExportPage::default()
        }
    }

    fn result(pages: Vec<ExportPage>, routes: Vec<ExportRoute>) -> ExportResult {
        ExportResult {
            version: 2,
            routes,
            not_found: Delivery::Static,
            pages,
            assets: Vec::new(),
            stylesheet: None,
        }
    }

    fn route(pattern: &str, guarded: bool, delivery: Delivery, ssr: bool) -> ExportRoute {
        ExportRoute {
            pattern: pattern.into(),
            guarded,
            delivery,
            ssr,
            paths: Vec::new(),
        }
    }

    #[test]
    fn paths_map_to_files_in_either_layout() {
        assert_eq!(route_file("/", false).unwrap(), "index.html");
        assert_eq!(route_file("/", true).unwrap(), "index.html");
        assert_eq!(route_file("/docs/x", false).unwrap(), "docs/x.html");
        assert_eq!(route_file("/docs/x", true).unwrap(), "docs/x/index.html");
        for bad in [
            "/docs/../x",
            "/a b",
            "/한글",
            "/feed.xml",
            "/a//b",
            "/a%20b",
        ] {
            assert!(route_file(bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_sitemap_lists_indexable_pages_only() {
        let mut hidden = page(Some("/draft"), &[]);
        hidden.noindex = true;
        let r = result(
            vec![
                page(Some("/"), &[]),
                page(Some("/a&b"), &[]),
                hidden,
                page(None, &[]),
            ],
            Vec::new(),
        );
        let xml = sitemap(&r);
        assert!(xml.contains("<loc>https://a.co/</loc>"), "{xml}");
        assert!(xml.contains("<loc>https://a.co/a&amp;b</loc>"), "{xml}");
        assert!(!xml.contains("draft"), "{xml}");
        assert_eq!(xml.matches("<url>").count(), 2, "{xml}");
    }

    #[test]
    fn old_paths_redirect_to_their_page_and_never_hide_one() {
        let r = result(
            vec![page(
                Some("/docs/install"),
                &["/install", "/old/install.html"],
            )],
            Vec::new(),
        );
        assert_eq!(
            redirects(&r, false).unwrap(),
            "/install /docs/install 301\n/old/install.html /docs/install 301\n"
        );
        assert_eq!(
            redirects(&r, true).unwrap(),
            "/install /docs/install/ 301\n/old/install.html /docs/install/ 301\n"
        );
        for bad in [
            vec![page(Some("/a"), &["/b"]), page(Some("/b"), &[])],
            vec![page(Some("/a"), &["/b/"]), page(Some("/b"), &[])],
            vec![page(Some("/a"), &["/x"]), page(Some("/c"), &["/x"])],
            vec![page(Some("/a"), &["/x/*"])],
            vec![page(Some("/a"), &["x"])],
            vec![page(Some("/a"), &["/"])],
        ] {
            assert!(
                redirects(&result(bad.clone(), Vec::new()), false).is_err(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn headers_cache_assets_forever_revalidate_the_rest_and_hide_pages_dev() {
        let h = headers("site").unwrap();
        assert!(h.starts_with(MARKER), "{h}");
        let assets = h.find("/assets/*").unwrap();
        let all = h.find("/*\n").unwrap();
        assert!(all < assets, "the detach must follow the broad rule:\n{h}");
        assert!(h[assets..].starts_with(
            "/assets/*\n  ! Cache-Control\n  Cache-Control: public, max-age=31536000, immutable\n"
        ));
        assert!(h.contains(&format!(
            "  Content-Security-Policy: {CONTENT_SECURITY_POLICY}\n"
        )));
        assert!(h.contains("https://:project.pages.dev/*\n  X-Robots-Tag: noindex\n"));
        assert!(h.contains("https://:version.:project.pages.dev/*\n  X-Robots-Tag: noindex\n"));
        assert!(h.lines().all(|l| l.len() <= 2_000));
    }

    #[test]
    fn routes_a_static_host_cannot_serve_are_refused() {
        let site = Site {
            origin: "https://a.co".into(),
            trailing_slash: false,
            link_hosts: None,
            search: false,
        };
        let bundle_dir = tempfile::tempdir().unwrap();
        // An empty verified bundle is enough: the refusal comes first.
        std::fs::write(
            bundle_dir.path().join("serge-bundle.json"),
            r#"{"version":1,"buildId":"01J00000000000000000000000","assets":[],"routes":[]}"#,
        )
        .unwrap();
        let bundle = VerifiedBundle::open(bundle_dir.path(), &[]).unwrap();
        let public = BTreeMap::new();
        for (r, word) in [
            (route("/live", false, Delivery::Csr, true), "ssr"),
            (route("/account", true, Delivery::Csr, false), "guard"),
            (route("/p/{id}", false, Delivery::Csr, false), "parameters"),
        ] {
            let res = result(
                Vec::new(),
                vec![route("/", false, Delivery::Static, false), r],
            );
            let input = Input {
                package: "site",
                site: &site,
                bundle: &bundle,
                result: &res,
                not_found: "",
                public: &public,
            };
            let e = files(&input).unwrap_err().to_string();
            assert!(e.contains(word), "{e}");
        }
    }

    #[test]
    fn a_folder_is_replaced_only_when_this_tool_wrote_it() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("site");
        let mut files = BTreeMap::new();
        files.insert("_headers".to_owned(), format!("{MARKER}\n").into_bytes());
        files.insert("docs/a.html".to_owned(), b"a".to_vec());
        write(&out, &files, |_| Ok(())).unwrap();
        files.remove("docs/a.html");
        files.insert("index.html".to_owned(), b"i".to_vec());
        write(&out, &files, |_| Ok(())).unwrap();
        assert!(!out.join("docs/a.html").exists(), "the old export is gone");
        assert_eq!(std::fs::read(out.join("index.html")).unwrap(), b"i");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(leftovers, ["site"], "no temporary folders stay");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&out), 0o755);
            assert_eq!(mode(&out.join("index.html")), 0o644);
        }
        let failed = write(&out, &BTreeMap::new(), |_| Err(Error::new("no index")));
        assert_eq!(failed.unwrap_err().message, "no index");
        assert!(out.join("index.html").is_file(), "the old site stays");
        let other = dir.path().join("mine");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("notes.txt"), "keep").unwrap();
        assert!(write(&other, &files, |_| Ok(())).is_err());
        assert_eq!(
            std::fs::read_to_string(other.join("notes.txt")).unwrap(),
            "keep"
        );
    }
}

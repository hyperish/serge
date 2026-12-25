//! The site fixture (`apps/serge-site`) through `hyve-serge`: its pages by
//! delivery mode, exported from its library (§3.2, §3.3), in the production
//! bundle and in the dev server (§3.6), and `public/` files at their own
//! addresses in both (§3.5 of `docs/03-adapters-and-pipeline.md`). What a
//! save does to the dev server is in `dev_pages.py`.
#![allow(missing_docs)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const SECURITY_TXT: &str = include_str!("../../serge-site/public/.well-known/security.txt");
/// In `content/docs/install.md`: drawn only by a `static` page.
const STATIC_ONLY: &str = "Only in the static install guide";
/// Every page of the site.
const PAGES: [&str; 7] = [
    "/",
    "/docs",
    "/docs/install",
    "/docs/markdown",
    "/docs/routing",
    "/about",
    "/search",
];

fn hyve_serge(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("serge-site-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `GET path` on `addr`: the status line and the body.
fn get(addr: &str, path: &str) -> (String, Vec<u8>) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a response head");
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let status = head.lines().next().unwrap_or_default().to_owned();
    (status, raw[split + 4..].to_vec())
}

/// Removes a bundle [`build`] wrote, and its site.
fn clean(out: &Path) {
    let _ = std::fs::remove_dir_all(out);
    let _ = std::fs::remove_dir_all(format!("{}-site", out.display()));
}

/// Builds the site's bundle into `out` (and its static site next to it,
/// so tests running at once do not share a folder).
fn build(out: &Path) {
    build_into(out, &PathBuf::from(format!("{}-site", out.display())));
}

/// A production bundle carries `public/` unhashed at the root, and lists
/// none of it as an asset.
#[test]
fn public_files_ship_at_their_own_addresses_in_the_bundle() {
    let out = scratch("bundle");
    build(&out);
    assert_eq!(
        std::fs::read_to_string(out.join(".well-known/security.txt")).unwrap(),
        SECURITY_TXT
    );
    let checked = serge_web_ssr::VerifiedBundle::open(&out, &["/v1"]).unwrap();
    assert!(
        checked
            .manifest
            .assets
            .iter()
            .all(|a| !a.url.ends_with("security.txt")),
        "a public file became a hashed asset"
    );
    clean(&out);
}

/// The prerendered page at `path` in a built bundle.
fn page(checked: &serge_web_ssr::VerifiedBundle, path: &str) -> String {
    let route = checked
        .manifest
        .routes
        .iter()
        .find(|r| r.pattern() == path)
        .unwrap_or_else(|| panic!("no route {path}"));
    assert!(
        matches!(route, serge_web_ssr::SergeRoute::Ssg { .. }),
        "{path} is not prerendered"
    );
    String::from_utf8(checked.pages[route.file().unwrap()].to_vec()).unwrap()
}

/// Each page's `Head` over the layout's (`docs/03-adapters-and-pipeline.md`
/// §3.4): its own title, the layout's defaults for what it does not set,
/// canonical and `og:url` from the site origin, and the page's icon in
/// place of the shell's empty one.
#[test]
fn every_page_gets_its_title_and_head() {
    let out = scratch("head");
    build(&out);
    let checked = serge_web_ssr::VerifiedBundle::open(&out, &["/v1"]).unwrap();
    let install = page(&checked, "/docs/install");
    for want in [
        "<title>Install · Serge site</title>",
        r#"<meta name="description" content="Install the hyve command, make a first project and open it in the browser.">"#,
        r#"<link rel="canonical" href="https://site.serge.example/docs/install">"#,
        r#"<meta property="og:title" content="Install · Serge site">"#,
        r#"<meta property="og:url" content="https://site.serge.example/docs/install">"#,
        r#"<meta name="twitter:card" content="summary">"#,
        r#"<link rel="icon" href="/favicon.svg" type="image/svg+xml">"#,
        r##"<meta name="theme-color" content="#0b0b0f">"##,
    ] {
        assert!(install.contains(want), "missing {want} in\n{install}");
    }
    assert_eq!(install.matches("<title>").count(), 1, "{install}");
    assert!(!install.contains("href=\"data:,\""), "{install}");
    assert!(!install.contains("noindex"), "{install}");

    let docs = page(&checked, "/docs");
    assert!(docs.contains(r#"<meta name="description" content="How to build with serge.">"#));
    let home = page(&checked, "/");
    assert!(home.contains("<title>Serge site</title>"), "{home}");
    assert!(home.contains(r#"<meta name="description" content="A small site built with serge.">"#));
    assert!(home.contains(r#"<link rel="canonical" href="https://site.serge.example/">"#));
    assert!(
        home.contains(r#"<script type="application/ld+json">{"@context":"https://schema.org""#)
    );
    let about = page(&checked, "/about");
    assert!(about.contains(
        r#"<meta property="og:image" content="https://site.serge.example/favicon.svg">"#
    ));
    // The hydrated page has its title before the wasm runs.
    let search = page(&checked, "/search");
    assert!(
        search.contains("<title>Search · Serge site</title>"),
        "{search}"
    );
    clean(&out);
}

/// The document pages are HTML a reader, a crawler and a screen reader use
/// without a script: landmarks, one title, a table and an image that keeps
/// its place. `web_asset!` names files the bundle has, by hash, and puts
/// only their address in the program.
#[test]
fn a_document_page_is_whole_html_and_its_assets_ship() {
    let out = scratch("content");
    build(&out);
    let checked = serge_web_ssr::VerifiedBundle::open(&out, &["/v1"]).unwrap();
    let shipped = |file: &str| {
        let bytes = std::fs::read(Path::new("../serge-site/web/img").join(file)).unwrap();
        let url = format!("/assets/{}/{file}", serge_web_ssr::digest(&bytes));
        assert_eq!(checked.assets[&url], bytes, "{file}");
        url
    };
    let (picture, card) = (shipped("route.svg"), shipped("card.png"));
    // Without the marks hydration looks for.
    let mut html = page(&checked, "/docs/routing");
    while let Some(at) = html.find(" data-serge-node=\"") {
        let value = at + " data-serge-node=\"".len();
        let end = value + html[value..].find('"').unwrap() + 1;
        html.replace_range(at..end, "");
    }
    for want in [
        r##"<a class="serge-skip-link" href="#content">Skip to content</a>"##,
        r#"aria-label="Site"><a class="serge-link" href="/">Home</a>"#,
        r#" id="content">"#,
        r#"<h1 class="serge-heading">Routing</h1>"#,
        r#"<h2 class="serge-heading" id="delivery">Delivery</h2>"#,
        r#"<code class="serge-code">{page}</code>"#,
        r#"<table aria-label="How a route is delivered">"#,
        r#"<code class="language-rust">feature()"#,
    ] {
        assert!(html.contains(want), "missing {want} in\n{html}");
    }
    let image = html.split("<img ").nth(1).expect("an image");
    let image = &image[..image.find('>').unwrap()];
    for want in [
        r#"alt="The address /docs/routing matches"#,
        r#"width="640" height="160""#,
        r#"loading="eager""#,
        &format!(r#"src="{picture}""#),
    ] {
        assert!(image.contains(want), "missing {want} in {image}");
    }
    let og = format!(r#"<meta property="og:image" content="https://site.serge.example{card}">"#);
    assert!(html.contains(&og), "{html}");
    for path in PAGES {
        let html = page(&checked, path);
        assert_eq!(html.matches("<h1").count(), 1, "{path}: {html}");
        assert_eq!(html.matches("<main").count(), 1, "{path}: {html}");
    }
    // The hydrated page names the card; the program has not the file.
    assert!(page(&checked, "/search").contains(&card));
    let wasm = std::fs::read(out.join("app_bg.wasm")).unwrap();
    let has = |needle: &[u8]| wasm.windows(needle.len()).any(|w| w == needle);
    let file = std::fs::read("../serge-site/web/img/card.png").unwrap();
    assert!(has(card.as_bytes()));
    assert!(!has(&file[60..160]), "the image is in the program");
    clean(&out);
}

/// A file of `content/` is a page: its front matter in the head, its text
/// as the elements of the content widgets, code in tokens, its picture a
/// hashed file of the bundle with its size, and links between files as
/// addresses.
#[test]
fn a_markdown_file_is_a_page() {
    let out = scratch("markdown");
    build(&out);
    let checked = serge_web_ssr::VerifiedBundle::open(&out, &["/v1"]).unwrap();
    let html = page(&checked, "/docs/markdown");
    let picture = std::fs::read("../serge-site/content/docs/img/build.svg").unwrap();
    let url = format!("/assets/{}/build.svg", serge_web_ssr::digest(&picture));
    assert_eq!(checked.assets[&url], picture);
    for want in [
        "<title>Pages in Markdown · Serge site</title>",
        "data-pagefind-body",
        r##"href="#what-the-build-checks""##,
        r#"id="what-the-build-checks""#,
        r#"href="/docs/install#linux""#,
        r#"<code class="language-rust"><span class="serge-com">/// One document."#,
        r#"<span class="serge-kw">fn</span> <span class="serge-fn">Doc</span>"#,
        r#"<code class="language-toml">"#,
        r#"<th class="serge-table-cell serge-center" scope="col""#,
        &format!(r#"width="640" height="120" src="{url}""#),
    ] {
        assert!(html.contains(want), "missing {want} in\n{html}");
    }
    assert!(page(&checked, "/docs/install").contains(r#"id="linux""#));
    // The compiler's own file in `web/content/` is no file of the app.
    assert!(checked.assets.keys().all(|u| !u.ends_with("/.gitignore")));
    clean(&out);
}

/// The site has no exporter executable: its pages come from its library
/// (`serge::exporter!`). Static pages carry no module script, and the code
/// only they draw stays out of the wasm; the hydrated page keeps both.
#[test]
fn static_pages_load_no_wasm_and_their_code_stays_out_of_it() {
    let out = scratch("delivery");
    build(&out);
    let checked = serge_web_ssr::VerifiedBundle::open(&out, &["/v1"]).unwrap();
    let page = |path: &str| page(&checked, path);
    // Every page links the app's `serge.css`, a hashed asset of the bundle,
    // so a static page has the styles no wasm injects.
    let sheet = checked
        .manifest
        .assets
        .iter()
        .find(|a| a.url.ends_with("/serge.css"))
        .expect("serge.css in the bundle");
    let css = String::from_utf8_lossy(&checked.assets[&sheet.url]);
    assert!(
        css.starts_with("/* serge.css: ")
            && css.contains("@media (prefers-color-scheme: dark)")
            && css.contains(".serge-link"),
        "{css}"
    );
    let link = format!(
        "<link rel=\"stylesheet\" id=\"serge-style\" href=\"{}\">",
        sheet.url
    );
    for path in PAGES.into_iter().filter(|p| *p != "/search") {
        let html = page(path);
        assert!(!html.contains("type=\"module\""), "{path}: {html}");
        assert!(!html.contains("data-serge-prerendered"), "{path}: {html}");
        assert!(html.contains(&link), "{path}: {html}");
        assert!(!html.contains("<style"), "{path}: {html}");
        assert!(
            html.contains("<meta name=\"color-scheme\" content=\"light dark\">"),
            "{path}: {html}"
        );
    }
    assert!(page("/docs/install").contains(STATIC_ONLY));
    assert!(page("/docs/routing").contains("How routes work"));
    let search = page("/search");
    assert!(search.contains("type=\"module\""), "{search}");
    assert!(search.contains("data-serge-prerendered") && search.contains("Search the site"));
    assert!(search.contains(&link), "{search}");
    // An unlisted document is not a page of the site.
    assert!(
        !checked
            .manifest
            .routes
            .iter()
            .any(|r| r.pattern().contains('{'))
    );
    assert_eq!(
        std::fs::read_to_string(out.join("index.html")).unwrap(),
        page("/")
    );

    let wasm = std::fs::read(out.join("app_bg.wasm")).unwrap();
    let text = String::from_utf8_lossy(&wasm);
    assert!(
        text.contains("Search the site"),
        "a hydrated page's text is in the wasm"
    );
    assert!(
        !text.contains(STATIC_ONLY),
        "a static page's code reached the wasm"
    );
    clean(&out);
}

/// The static export (`docs/03-adapters-and-pipeline.md` §3.6): a folder a
/// plain static host serves, with a file per page, the hashed assets the
/// pages link, `404.html`, `public/`, `sitemap.xml`, `robots.txt`,
/// `_redirects` and `_headers`, and the line that deploys it.
#[test]
fn the_build_writes_a_static_site_folder() {
    let out = scratch("export-bundle");
    let site = scratch("export-site");
    let run = hyve_serge(&[
        "build",
        "--debug",
        "-p",
        "serge-site",
        "--out",
        out.to_str().unwrap(),
        "--site-out",
        site.to_str().unwrap(),
    ]);
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{said}");
    assert!(
        said.contains(&format!("wrangler pages deploy {}", site.display())),
        "{said}"
    );
    let read = |name: &str| {
        std::fs::read_to_string(site.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let mut named = 0;
    for (file, title) in [
        ("index.html", "Serge site"),
        ("docs.html", "Docs · Serge site"),
        ("docs/install.html", "Install · Serge site"),
        ("docs/markdown.html", "Pages in Markdown · Serge site"),
        ("docs/routing.html", "Routing · Serge site"),
        ("about.html", "About · Serge site"),
        ("search.html", "Search · Serge site"),
        ("404.html", "Not found · Serge site"),
    ] {
        let html = read(file);
        assert!(
            html.contains(&format!("<title>{title}</title>")),
            "{file}: {html}"
        );
        let module = html.contains("type=\"module\"");
        assert_eq!(module, file == "search.html", "{file}: {html}");
        // Every hashed URL the page links is in the folder.
        for (at, _) in html.match_indices("\"/assets/") {
            let url = &html[at + 2..];
            let url = &url[..url.find('"').unwrap()];
            assert!(site.join(url).is_file(), "{file} links missing {url}");
        }
        // So is an asset its head names by the site's own address.
        let own = "\"https://site.serge.example/assets/";
        for (at, _) in html.match_indices(own) {
            let url = &html[at + "\"https://site.serge.example/".len()..];
            let url = &url[..url.find('"').unwrap()];
            assert!(site.join(url).is_file(), "{file} names missing {url}");
            named += 1;
        }
    }
    assert_eq!(named, 2, "the routing guide's and the search page's cards");
    let not_found = read("404.html");
    assert!(not_found.contains("This page is not here"));
    assert!(not_found.contains(r#"<meta name="robots" content="noindex">"#));
    assert!(!not_found.contains("rel=\"canonical\""));
    assert_eq!(read(".well-known/security.txt"), SECURITY_TXT);
    assert!(site.join("favicon.svg").is_file());
    assert!(!site.join("serge-bundle.json").exists() && !site.join("pages").exists());

    let sitemap = read("sitemap.xml");
    for path in PAGES {
        let loc = format!("<loc>https://site.serge.example{path}</loc>");
        assert!(sitemap.contains(&loc), "{loc} in {sitemap}");
    }
    assert_eq!(sitemap.matches("<loc>").count(), PAGES.len(), "{sitemap}");
    assert_eq!(
        read("robots.txt"),
        "User-agent: *\nAllow: /\n\nSitemap: https://site.serge.example/sitemap.xml\n"
    );
    assert_eq!(read("_redirects"), "/install /docs/install 301\n");
    // The search index has the documents, and no other page: its pieces are
    // one per page.
    assert!(site.join("pagefind/pagefind.js").is_file());
    let indexed = std::fs::read_dir(site.join("pagefind/fragment")).unwrap();
    assert_eq!(indexed.count(), 3, "the pages of /docs");
    for (file, marked) in [
        ("docs/install.html", true),
        ("search.html", false),
        ("docs.html", false),
    ] {
        assert_eq!(read(file).contains("data-pagefind-body"), marked, "{file}");
    }
    let headers = read("_headers");
    assert!(
        headers.contains("/assets/*\n  ! Cache-Control\n"),
        "{headers}"
    );
    assert!(headers.contains(serge_web_ssr::CONTENT_SECURITY_POLICY));

    // Under `hyve build` the folder is reported for hyve to show last.
    let report = site.with_extension("report");
    let run = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(["build", "--debug", "-p", "serge-site", "--out"])
        .arg(&out)
        .arg("--site-out")
        .arg(&site)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HYVE_STAGE_REPORT", &report)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!String::from_utf8_lossy(&run.stderr).contains("wrangler"));
    assert_eq!(
        std::fs::read_to_string(&report).unwrap(),
        format!("site\tserge-site\t{}\n", site.display())
    );
    let _ = std::fs::remove_file(report);

    // A second build replaces the folder.
    let stale = site.join("docs/stale.html");
    std::fs::write(&stale, "old").unwrap();
    build_into(&out, &site);
    assert!(!stale.exists(), "the folder is written afresh");
    let _ = std::fs::remove_dir_all(out);
    let _ = std::fs::remove_dir_all(site);
}

fn build_into(out: &Path, site: &Path) {
    let run = hyve_serge(&[
        "build",
        "--debug",
        "-p",
        "serge-site",
        "--out",
        out.to_str().unwrap(),
        "--site-out",
        site.to_str().unwrap(),
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// The dev server on the site, stopped when `check` returns.
fn with_dev_server(check: impl FnOnce(&str)) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(["dev", "--web", "--no-watch", "-p", "serge-site"])
        .args(["--port", "0"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HYVE_STAGE_LIFELINE", "stdin")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let err = BufReader::new(child.stderr.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut said = String::new();
        for line in err.lines().map_while(Result::ok) {
            if let Some(rest) = line.split(" at http://").nth(1) {
                let _ = tx.send(rest.trim_end_matches('/').to_owned());
            }
            said.push_str(&line);
            said.push('\n');
        }
        said
    });
    let Ok(addr) = rx.recv_timeout(Duration::from_secs(600)) else {
        let _ = child.kill();
        panic!("never served:\n{}", reader.join().unwrap());
    };
    check(&addr);
    drop(child.stdin.take());
    let status = child.wait().unwrap();
    let said = reader.join().unwrap();
    assert!(status.success(), "{status}\n{said}");
}

/// The dev server serves `public/` at the same addresses, and `web_asset!`
/// files by hash, while that is their hash.
#[test]
fn the_dev_server_serves_public_files_at_their_own_addresses() {
    with_dev_server(|addr| {
        let (status, body) = get(addr, "/.well-known/security.txt");
        assert!(status.contains(" 200 "), "{status}");
        assert_eq!(String::from_utf8(body).unwrap(), SECURITY_TXT);
        let card = std::fs::read("../serge-site/web/img/card.png").unwrap();
        let sha = serge_web_ssr::digest(&card);
        let (status, body) = get(addr, &format!("/assets/{sha}/card.png"));
        assert!(status.contains(" 200 ") && body == card, "{status}");
        let other = "0".repeat(64);
        let (status, _) = get(addr, &format!("/assets/{other}/card.png"));
        assert!(status.contains(" 404 "), "{status}");
    });
}

/// The dev server answers with the pages a build would write, though the
/// wasm draws only `/search`: each with its title and head, the app's
/// stylesheet and the reload script, and the app's 404 page elsewhere.
#[test]
fn the_dev_server_shows_the_exported_pages() {
    with_dev_server(|addr| {
        let page = |path: &str, status: &str| {
            let (said, body) = get(addr, path);
            assert!(said.contains(status), "{path}: {said}");
            String::from_utf8(body).unwrap()
        };
        for path in PAGES {
            let html = page(path, " 200 ");
            let canonical =
                format!(r#"<link rel="canonical" href="https://site.serge.example{path}">"#);
            assert!(html.contains(&canonical), "{path}: {html}");
            assert_eq!(html.matches("<h1").count(), 1, "{path}: {html}");
            // Only the page the browser takes over loads the program.
            let hydrated = path == "/search";
            for mark in ["type=\"module\"", "data-serge-prerendered"] {
                assert_eq!(html.contains(mark), hydrated, "{path}: {mark}: {html}");
            }
            assert!(html.contains("/__serge/events"), "{path}: {html}");
            let sheet = html
                .split(r#"<link rel="stylesheet" id="serge-style" href=""#)
                .nth(1)
                .unwrap_or_else(|| panic!("{path} has no stylesheet: {html}"));
            let css = page(&sheet[..sheet.find('"').unwrap()], " 200 ");
            assert!(css.starts_with("/* serge.css: "), "{css}");
        }
        let install = page("/docs/install", " 200 ");
        assert!(install.contains("<title>Install · Serge site</title>"));
        assert!(install.contains(STATIC_ONLY), "{install}");
        // As the router reads an address: a slash at the end and a query
        // change nothing.
        assert_eq!(page("/docs/install/?from=mail", " 200 "), install);
        assert_eq!(page("/index.html", " 200 "), page("/", " 200 "));
        for path in ["/nope", "/docs/nope"] {
            let html = page(path, " 404 ");
            assert!(html.contains("This page is not here"), "{path}: {html}");
            assert!(html.contains("/__serge/events"), "{path}: {html}");
        }
    });
}

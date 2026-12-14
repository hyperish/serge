//! The site fixture (`apps/serge-site`) through `hyve-serge`: its pages by
//! delivery mode, exported from its library (§3.2, §3.3), and `public/`
//! files at their own addresses in the dev server and the production
//! bundle (§3.5 of `docs/03-adapters-and-pipeline.md`).
#![allow(missing_docs)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const SECURITY_TXT: &str = include_str!("../../serge-site/public/.well-known/security.txt");
/// `serge_site::STATIC_ONLY`: drawn only by a `static` page.
const STATIC_ONLY: &str = "Only in the static install guide";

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

fn build(out: &Path) {
    let out = hyve_serge(&[
        "build",
        "--debug",
        "-p",
        "serge-site",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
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
    let _ = std::fs::remove_dir_all(out);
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
        r#"<meta name="description" content="A small site built with serge.">"#,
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
    let _ = std::fs::remove_dir_all(out);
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
    for path in ["/", "/docs", "/docs/install", "/docs/routing", "/about"] {
        let html = page(path);
        assert!(!html.contains("type=\"module\""), "{path}: {html}");
        assert!(!html.contains("data-serge-prerendered"), "{path}: {html}");
        // The base stylesheet the runtime would inject comes with the page.
        assert!(
            html.contains("<style id=\"serge-style\">:root {") && html.contains(".serge-link"),
            "{path}: {html}"
        );
    }
    assert!(page("/docs/install").contains(STATIC_ONLY));
    assert!(page("/docs/routing").contains("How routes work"));
    let search = page("/search");
    assert!(search.contains("type=\"module\""), "{search}");
    assert!(search.contains("data-serge-prerendered") && search.contains("Search the site"));
    assert!(!search.contains("serge-style"), "{search}");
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
    let _ = std::fs::remove_dir_all(out);
}

/// The dev server serves `public/` at the same addresses.
#[test]
fn the_dev_server_serves_public_files_at_their_own_addresses() {
    let port = 19_000 + (std::process::id() % 900) as u16;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(["dev", "--web", "--no-watch", "-p", "serge-site"])
        .args(["--port", &port.to_string()])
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
    let (status, body) = get(&addr, "/.well-known/security.txt");
    assert!(status.contains(" 200 "), "{status}");
    assert_eq!(String::from_utf8(body).unwrap(), SECURITY_TXT);
    drop(child.stdin.take());
    let status = child.wait().unwrap();
    let said = reader.join().unwrap();
    assert!(status.success(), "{status}\n{said}");
}

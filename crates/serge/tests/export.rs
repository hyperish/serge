//! Page export as `hyve-serge build` asks for it
//! (`docs/03-adapters-and-pipeline.md` §3.2, §3.3): export v2 through the
//! library entry `serge::exporter!` defines, and export v1 for a builder
//! that sends no request.
#![cfg(not(target_arch = "wasm32"))]
#![allow(missing_docs)]

use std::ffi::CString;
use std::process::Command;

use hyve::prelude::*;
use serge::Delivery;
use serge::prelude::*;
use serge::ssr::export::{ExportRequest, ExportResult, OUTPUT_ENV, VERSION};

#[component]
pub fn Home() -> Element {
    let url = serge::export_asset("hello.txt", b"hello");
    ui! { View { Text { "Home page" } Text { "{url}" } } }
}

#[component]
pub fn Post(slug: Path<String>) -> Element {
    let slug = slug.as_str().to_owned();
    let title = format!("Post {slug}");
    ui! { View { Head { title: title.clone(), description: "A post" } Text { "Post {slug}" } } }
}

#[component]
pub fn Live() -> Element {
    ui! { View { Text { "Live page" } } }
}

#[component]
pub fn Account() -> Element {
    ui! { View { Text { "Your account" } } }
}

#[component]
pub fn Missing() -> Element {
    ui! { View { Text { "Nothing here" } } }
}

pub fn app() -> SergeApp {
    SergeApp::new()
        .title("Export test")
        .provide(AuthState::new(false))
        .feature(
            feature()
                .static_route("/", Home)
                .hydrate_route("/posts/{slug}", Post)
                .paths(|| ["/posts/a", "/posts/b"])
                .route("/live", Live),
        )
        .feature(
            feature()
                .wrap(RequireAuth::redirect("/"))
                .route("/account", Account),
        )
        .static_not_found(Missing)
}

serge::exporter!(app);

fn request() -> ExportRequest {
    ExportRequest {
        version: VERSION,
        ssg: Vec::new(),
        ssr: Vec::new(),
        origin: Some("https://example.com".into()),
        assets_dir: None,
        trailing_slash: false,
    }
}

fn c_path(path: &std::path::Path) -> CString {
    CString::new(path.to_str().unwrap()).unwrap()
}

/// Runs the library entry as the export host does: the status, and the
/// result when it is 0.
#[allow(unsafe_code)] // Calling the C entry `serge::exporter!` defines.
fn export(request: &ExportRequest) -> (i32, Option<ExportResult>) {
    let dir = tempfile::tempdir().unwrap();
    let (input, output) = (dir.path().join("request.json"), dir.path().join("out.json"));
    std::fs::write(&input, serde_json::to_vec(request).unwrap()).unwrap();
    // SAFETY: two NUL-terminated paths that outlive the call.
    let code = unsafe { serge_export_v2(c_path(&input).as_ptr(), c_path(&output).as_ptr()) };
    let result =
        (code == 0).then(|| serde_json::from_slice(&std::fs::read(output).unwrap()).unwrap());
    (code, result)
}

fn route<'a>(result: &'a ExportResult, pattern: &str) -> &'a serge::ssr::export::ExportRoute {
    result
        .routes
        .iter()
        .find(|r| r.pattern == pattern)
        .unwrap_or_else(|| panic!("no route {pattern}"))
}

#[test]
fn one_run_exports_every_listed_path_and_the_not_found_page() {
    let (code, result) = export(&request());
    assert_eq!(code, 0);
    let result = result.unwrap();
    assert_eq!(result.version, 2);
    assert_eq!(result.not_found, Delivery::Static);

    let home = route(&result, "/");
    assert_eq!(
        (home.delivery, home.paths.as_slice()),
        (Delivery::Static, &["/".to_owned()][..])
    );
    let posts = route(&result, "/posts/{slug}");
    assert_eq!(posts.delivery, Delivery::Hydrate);
    assert_eq!(posts.paths, ["/posts/a", "/posts/b"]);
    let live = route(&result, "/live");
    assert_eq!((live.delivery, live.paths.len()), (Delivery::Csr, 0));
    let account = route(&result, "/account");
    assert!(account.guarded && account.delivery == Delivery::Csr);

    let paths: Vec<_> = result.pages.iter().map(|p| p.path.as_deref()).collect();
    assert_eq!(paths, [Some("/"), Some("/posts/a"), Some("/posts/b"), None]);
    let post = &result.pages[1];
    assert!(post.html.contains("Post a"), "{}", post.html);
    assert_eq!(post.status, 200);
    assert_eq!(post.title, "Post a");
    assert!(
        post.head
            .contains(r#"<meta name="description" content="A post">"#),
        "{}",
        post.head
    );
    assert!(
        post.head
            .contains(r#"<link rel="canonical" href="https://example.com/posts/a">"#)
    );
    // A page without a `Head` has the app's title.
    assert_eq!(result.pages[0].title, "Export test");
    assert!(!post.noindex);
    assert_eq!(
        post.canonical.as_deref(),
        Some("https://example.com/posts/a")
    );
    assert_eq!(
        result.pages[0].canonical.as_deref(),
        Some("https://example.com/")
    );

    let missing = &result.pages[3];
    assert!(missing.html.contains("Nothing here"), "{}", missing.html);
    assert_eq!((missing.status, missing.noindex), (404, true));
    assert!(
        missing
            .head
            .contains(r#"<meta name="robots" content="noindex">"#)
    );
    assert_eq!(missing.canonical, None);
    // The app's `serge.css`, which the builder links from every page.
    assert_eq!(
        result.stylesheet.as_deref(),
        Some(serge::stylesheet(&serge::Palette::DEFAULT).as_str())
    );
}

#[test]
fn files_made_while_exporting_come_back_as_assets() {
    let dir = tempfile::tempdir().unwrap();
    let mut req = request();
    req.assets_dir = Some(dir.path().to_str().unwrap().into());
    let (code, result) = export(&req);
    assert_eq!(code, 0);
    let result = result.unwrap();
    assert_eq!(result.assets.len(), 1, "one asset, recorded once");
    let asset = &result.assets[0];
    assert_eq!(
        (asset.name.as_str(), asset.media_type.as_str()),
        ("hello.txt", "text/plain")
    );
    assert_eq!(
        std::fs::read(dir.path().join(&asset.file)).unwrap(),
        b"hello"
    );
    // The page links the URL the bundle will serve it at.
    assert!(result.pages[0].html.contains(&asset.url()));
    assert_eq!(asset.url(), serge::export_asset("hello.txt", b"hello"));
}

#[test]
fn a_cargo_ssg_path_turns_a_route_hydrated() {
    let mut req = request();
    req.ssg = vec!["/live".into()];
    let (code, result) = export(&req);
    assert_eq!(code, 0);
    let live_route = route(result.as_ref().unwrap(), "/live").clone();
    assert_eq!(live_route.delivery, Delivery::Hydrate);
    assert_eq!(live_route.paths, ["/live"]);
}

#[test]
fn what_cannot_be_prerendered_fails_the_export() {
    assert_eq!(export(&request()).0, 0, "the unchanged request exports");
    // A guarded route, a path no route draws, a static route served by
    // orbic and another protocol version.
    for change in [
        |r: &mut ExportRequest| r.ssg = vec!["/account".into()],
        |r: &mut ExportRequest| r.ssg = vec!["/nowhere".into()],
        |r: &mut ExportRequest| r.ssr = vec!["/".into()],
        |r: &mut ExportRequest| r.version = 3,
    ] {
        let mut req = request();
        change(&mut req);
        assert_eq!(export(&req).0, 1, "{req:?}");
    }
}

/// Runs this test binary's `v1_child` with the v1 environment.
fn v1(path: Option<&str>) -> String {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("out");
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "v1_child", "--nocapture", "--test-threads=1"])
        .env("SERGE_EXPORT_TEST_CHILD", "1")
        .env(OUTPUT_ENV, &output)
        .env_remove(serge::ssr::export::REQUEST_ENV);
    match path {
        Some(path) => cmd.env("SERGE_EXPORT_PATH", path),
        None => cmd.env_remove("SERGE_EXPORT_PATH"),
    };
    let status = cmd.status().unwrap();
    assert!(status.success(), "{status}");
    std::fs::read_to_string(output).unwrap()
}

/// The app as its executable runs it, under the environment [`v1`] gives.
#[test]
fn v1_child() {
    if std::env::var_os("SERGE_EXPORT_TEST_CHILD").is_some() {
        app().run();
    }
}

/// A builder from before export v2 sets no request: the app answers v1,
/// the route list and then one path's HTML.
#[test]
fn a_builder_without_a_request_gets_export_v1() {
    let routes: Vec<(String, bool)> = serde_json::from_str(&v1(None)).unwrap();
    assert_eq!(
        routes,
        [
            ("/".to_owned(), false),
            ("/posts/{slug}".to_owned(), false),
            ("/live".to_owned(), false),
            ("/account".to_owned(), true),
        ]
    );
    assert!(v1(Some("/posts/b")).contains("Post b"));
}

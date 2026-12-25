//! A development build (`docs/03-adapters-and-pipeline.md` §3.6, 개발 서버의
//! 페이지): the app's wasm and files, and for an app with `static` routes
//! the documents its exporter makes, as a production build has them. The
//! client draws no `static` route, so without them the dev server could not
//! show one.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use serge_web_ssr::Pattern;

use crate::exporter::{self, EXPORTER_MACRO, Exported, mentions};
use crate::pages::{self, Served};
use crate::tools::Tools;
use crate::{BuildOptions, Error, Package, Workspace};

/// What the sources of an app with `static` routes have.
const STATIC_ROUTES: [&str; 2] = ["static_route", "static_not_found"];

fn failed(e: impl std::fmt::Display) -> Error {
    Error::new(format!("building for the dev server: {e}"))
}

/// A finished development build, which [`crate::DevServer`] serves.
#[derive(Debug)]
pub struct DevBuild {
    dir: tempfile::TempDir,
    pages: Option<DevPages>,
}

impl DevBuild {
    /// The folder with the wasm and the app's files.
    pub(crate) fn dir(&self) -> &Path {
        self.dir.path()
    }

    /// The app's pages, if it exports them.
    pub(crate) fn pages(&self) -> Option<&DevPages> {
        self.pages.as_ref()
    }
}

/// The addresses of an exported app and what they are answered with.
#[derive(Debug)]
pub(crate) struct DevPages {
    /// The document of each exported path.
    exported: BTreeMap<String, String>,
    /// The routes answered with the shell, for the browser to draw.
    drawn: Vec<Pattern>,
    shell: String,
    not_found: Option<String>,
}

/// `path` without a trailing slash, as routes are compared.
fn normal(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { "/" } else { trimmed }
}

impl DevPages {
    fn new(made: pages::Documents) -> Result<DevPages, Error> {
        let (mut exported, mut drawn) = (BTreeMap::new(), Vec::new());
        for (pattern, served) in made.routes {
            match served {
                Served::Document(html) => {
                    exported.insert(normal(&pattern).to_owned(), html);
                }
                // The dev server renders nothing at request time.
                Served::Shell | Served::Ssr => {
                    drawn.push(Pattern::parse(&pattern).map_err(failed)?);
                }
            }
        }
        Ok(DevPages {
            exported,
            drawn,
            shell: made.app_shell,
            not_found: made.not_found,
        })
    }

    /// The document exported for `path`.
    pub(crate) fn exported(&self, path: &str) -> Option<&str> {
        self.exported.get(normal(path)).map(String::as_str)
    }

    /// The status and page for a `path` that is neither exported nor a file:
    /// the shell where the browser draws a route, else the not-found page.
    pub(crate) fn fallback(&self, path: &str) -> (&'static str, &str) {
        match &self.not_found {
            Some(page) if !self.drawn.iter().any(|p| p.matches(path).is_some()) => {
                ("404 Not Found", page)
            }
            _ => ("200 OK", &self.shell),
        }
    }
}

/// Builds `package` for the dev server into a folder of its own
/// (`opts.out_dir` is not used).
pub fn build_dev(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
) -> Result<DevBuild, Error> {
    let dir = tempfile::Builder::new()
        .prefix("serge-web-")
        .tempdir()
        .map_err(failed)?;
    let opts = BuildOptions {
        out_dir: Some(dir.path().into()),
        ..opts.clone()
    };
    let pages = if exports(package)? {
        export(ws, package, &opts, dir.path())?
    } else {
        crate::bundle::build_web(ws, package, &opts)?;
        None
    };
    Ok(DevBuild { dir, pages })
}

/// Whether the dev server needs the app's pages exported: it has `static`
/// routes, and something that exports them. Other apps are drawn by the
/// browser alone, and their exporter may be the desktop program with its
/// native stack.
fn exports(package: &Package) -> Result<bool, Error> {
    if crate::site::site(package)?.is_some() {
        return Ok(true);
    }
    if !mentions(&package.dir, &STATIC_ROUTES) {
        return Ok(false);
    }
    let exporter =
        package.delivery.get("export").is_some() || mentions(&package.dir, &[EXPORTER_MACRO]);
    if !exporter {
        no_exporter(package);
    }
    Ok(exporter)
}

fn no_exporter(package: &Package) {
    eprintln!(
        "hyve-serge: the `static` pages of `{}` are not shown, because it has no page exporter\n  hint: add `serge::exporter!(app);` to its library",
        package.name
    );
}

/// Builds the wasm into `dir`, and the pages.
fn export(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    dir: &Path,
) -> Result<Option<DevPages>, Error> {
    // The library for this computer comes out of the wasm's own `cargo
    // build`, unless the app has a window: its library then shares the
    // window's dependencies, which are built without naming a target.
    let host = if package.delivery.get("export").is_none() && package.desktop == Some(false) {
        Some(host(&ws.root)?)
    } else {
        None
    };
    let wasm = crate::bundle::compile(ws, package, opts, None, host)?;
    let work = tempfile::tempdir().map_err(failed)?;
    // Side by side: macOS takes about 0.3 s to check a library it has not
    // seen before it loads it.
    let (bundled, answer) = std::thread::scope(|s| {
        let answer = s.spawn(|| answer(ws, package, opts, host, work.path()));
        let bundled = crate::bundle::bundle(ws, package, opts, None, &wasm);
        (bundled, answer.join())
    });
    bundled?;
    let answer = answer.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
    let result = match answer {
        Some(Exported::V2(result)) => result,
        // An older serge, which has no `static` routes.
        Some(Exported::V1(_)) => return Ok(None),
        None => {
            no_exporter(package);
            return Ok(None);
        }
    };
    let public = crate::public::files(package)?;
    let index = std::fs::read_to_string(dir.join("index.html")).map_err(failed)?;
    let shell = pages::prepare_shell(&index, public.contains_key("favicon.ico"))?;
    exporter::generated_assets(&result, work.path(), dir)?;
    let sheet = exporter::stylesheet_asset(&result, dir)?;
    let made = pages::documents(&shell, &result, sheet.as_ref().map(|s| s.url.as_str()))?;
    let pages = DevPages::new(made)?;
    crate::public::check(&public, pages.exported.keys().map(String::as_str))?;
    Ok(Some(pages))
}

/// What the app's exporter answers, with the files it generates in `work`;
/// `None` for an app without one. `host` names the target the library was
/// built for with the wasm; without it the exporter is built here.
fn answer(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    host: Option<&str>,
    work: &Path,
) -> Result<Option<Exported>, Error> {
    let exporter = match host {
        Some(_) => exporter::library(ws, package, opts, host),
        None => exporter::find(ws, package, opts, true)?,
    };
    match exporter {
        Some(exporter) => exporter.run(package, &exporter::export_request(package, work)?, work),
        None => Ok(None),
    }
}

/// The target of this computer, asked once: a dev server builds with one
/// toolchain.
fn host(root: &Path) -> Result<&'static str, Error> {
    static HOST: OnceLock<String> = OnceLock::new();
    if let Some(host) = HOST.get() {
        return Ok(host);
    }
    let host = Tools::from_env().host(root)?;
    Ok(HOST.get_or_init(|| host))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn documents(not_found: Option<&str>) -> DevPages {
        let served = |pattern: &str, served| (pattern.to_owned(), served);
        DevPages::new(pages::Documents {
            shell: "linked".into(),
            app_shell: "shell".into(),
            routes: vec![
                served("/", Served::Document("home".into())),
                served("/docs/install", Served::Document("install".into())),
                served("/notes/{id}", Served::Shell),
                served("/orders/{id}", Served::Ssr),
            ],
            not_found: not_found.map(str::to_owned),
        })
        .unwrap()
    }

    #[test]
    fn an_address_gets_its_document_the_shell_or_the_not_found_page() {
        let pages = documents(Some("missing"));
        for (path, page) in [
            ("/", Some("home")),
            ("/docs/install", Some("install")),
            ("/docs/install/", Some("install")),
            ("/docs", None),
            ("/notes/7", None),
        ] {
            assert_eq!(pages.exported(path), page, "{path}");
        }
        // The browser draws `csr` routes, and here `ssr` ones too.
        for path in ["/notes/7", "/orders/7/"] {
            assert_eq!(pages.fallback(path), ("200 OK", "shell"), "{path}");
        }
        for path in ["/docs", "/notes", "/docs/nope"] {
            assert_eq!(pages.fallback(path), ("404 Not Found", "missing"), "{path}");
        }
        // An exporter that names no not-found page leaves it to the browser.
        assert_eq!(documents(None).fallback("/nope"), ("200 OK", "shell"));
    }

    /// Only an app with `static` pages and a way to export them pays for its
    /// exporter: a template's `export` is its desktop program.
    #[test]
    fn only_an_app_with_static_pages_is_exported() {
        let app = |delivery: &serde_json::Value, source: &str| {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join("src")).unwrap();
            std::fs::write(dir.path().join("src/lib.rs"), source).unwrap();
            exports(&Package {
                delivery: delivery.clone(),
                name: "app".into(),
                dir: dir.path().into(),
                lib_name: Some("app".into()),
                cdylib: true,
                web: true,
                desktop: None,
                bins: vec!["app".into()],
                features: Vec::new(),
            })
            .unwrap()
        };
        let none = serde_json::Value::Null;
        let bin = serde_json::json!({ "export": "app", "ssg": ["/"] });
        let site = serde_json::json!({ "site": { "origin": "https://a.co" } });
        let drawn = r#"feature().route("/", Home)"#;
        let shown = r#"feature().static_route("/", Home)"#;
        assert!(!app(&bin, drawn));
        assert!(!app(&none, &format!("{drawn} serge::exporter!(app);")));
        assert!(!app(&none, shown), "nothing exports it");
        assert!(app(&bin, shown));
        assert!(app(&none, &format!("{shown} serge::exporter!(app);")));
        assert!(app(&site, drawn));
    }
}

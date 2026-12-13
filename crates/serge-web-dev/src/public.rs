//! An app's `public/` folder (`docs/03-adapters-and-pipeline.md` §3.5):
//! files with fixed addresses (`robots.txt`, `favicon.ico`,
//! `.well-known/*`, OG images) that are copied unhashed and unchanged to
//! the root of the dev bundle, the production bundle and the static
//! export.

use std::collections::BTreeMap;
use std::path::Path;

use crate::{Error, Package};

/// Names a production bundle or a static export writes itself; a public
/// file may not take them. `robots.txt` is not here: the app's own one is
/// used instead of the generated one.
const GENERATED: [&str; 6] = [
    "index.html",
    "404.html",
    "serge-bundle.json",
    "sitemap.xml",
    "_headers",
    "_redirects",
];

/// Folders of the bundle and the export.
const RESERVED_DIRS: [&str; 2] = ["assets", "pages"];

/// The files under the package's `public/`, by `/`-separated relative path.
/// Empty when there is no `public/`.
pub(crate) fn files(package: &Package) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let dir = package.dir.join("public");
    let mut out = BTreeMap::new();
    if dir.is_dir() {
        walk(&dir, "", &mut out)
            .map_err(|e| Error::new(format!("reading {}: {e}", dir.display())))?;
    }
    Ok(out)
}

fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) -> std::io::Result<()> {
    let mut entries = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_str().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "non-UTF-8 file name")
        })?;
        if name.contains('\\') {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("`{name}`: a backslash in a public file name"),
            ));
        }
        let path = format!("{prefix}{name}");
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("`{path}` is a symbolic link"),
            ));
        } else if kind.is_dir() {
            walk(&entry.path(), &format!("{path}/"), out)?;
        } else {
            out.insert(path, std::fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// Fails when a public file takes an address the build writes: a generated
/// file, the `assets/` or `pages/` folder, or a route's HTML (`about.html`
/// or `about/index.html` for the route path `/about`). `routes` are the
/// concrete paths that get an HTML file.
pub(crate) fn check<'a>(
    public: &BTreeMap<String, Vec<u8>>,
    routes: impl IntoIterator<Item = &'a str>,
) -> Result<(), Error> {
    let mut route_files = BTreeMap::new();
    for path in routes {
        for file in route_files_for(path) {
            route_files.insert(file, path);
        }
    }
    for name in public.keys() {
        let first = name.split('/').next().unwrap_or("");
        let taken = if GENERATED.contains(&name.as_str()) {
            Some("a file the build writes".to_owned())
        } else if name.contains('/') && RESERVED_DIRS.contains(&first) {
            Some(format!("the build's `{first}/` folder"))
        } else {
            route_files
                .get(name.as_str())
                .map(|p| format!("the HTML of the route `{p}`"))
        };
        if let Some(what) = taken {
            return Err(
                Error::new(format!("public/{name} takes the address of {what}"))
                    .hint("rename or remove the file in `public/`"),
            );
        }
    }
    Ok(())
}

/// Fails when a public file and a file of the web build (the app's `web/`,
/// or what `wasm-bindgen` writes) share an address: the dev server and a
/// debug bundle serve both at their own names.
pub(crate) fn check_web(public: &BTreeMap<String, Vec<u8>>, web: &Path) -> Result<(), Error> {
    for name in public.keys() {
        if ["app.js", "app_bg.wasm"].contains(&name.as_str()) || web.join(name).exists() {
            return Err(Error::new(format!(
                "public/{name} and the web build's {name} share an address"
            ))
            .hint("keep the file in one of `web/` and `public/`"));
        }
    }
    Ok(())
}

/// The two files a route path's HTML can be written as (`/` is
/// `index.html`).
fn route_files_for(path: &str) -> [String; 2] {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return ["index.html".into(), "index.html".into()];
    }
    [format!("{trimmed}.html"), format!("{trimmed}/index.html")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public(names: &[&str]) -> BTreeMap<String, Vec<u8>> {
        names.iter().map(|n| (n.to_string(), Vec::new())).collect()
    }

    #[test]
    fn fixed_address_files_pass() {
        let ok = public(&[
            "robots.txt",
            "favicon.ico",
            ".well-known/security.txt",
            "og/docs.png",
            "google1234.html",
            "assets.txt",
        ]);
        check(&ok, ["/", "/docs", "/docs/install"]).unwrap();
    }

    #[test]
    fn taken_addresses_fail() {
        for (name, why) in [
            ("index.html", "a file the build writes"),
            ("404.html", "a file the build writes"),
            ("sitemap.xml", "a file the build writes"),
            ("_headers", "a file the build writes"),
            ("_redirects", "a file the build writes"),
            ("serge-bundle.json", "a file the build writes"),
            ("assets/x.png", "`assets/` folder"),
            ("pages/a.html", "`pages/` folder"),
            ("docs.html", "route `/docs`"),
            ("docs/install/index.html", "route `/docs/install`"),
        ] {
            let e = check(&public(&[name]), ["/", "/docs", "/docs/install"]).unwrap_err();
            assert!(e.message.contains(why), "{name}: {}", e.message);
            assert!(e.message.contains(name), "{name}: {}", e.message);
        }
    }

    #[test]
    fn files_are_read_by_relative_path_and_links_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = Package {
            delivery: serde_json::Value::Null,
            name: "site".into(),
            dir: dir.path().into(),
            lib_name: None,
            cdylib: false,
            web: true,
            desktop: None,
            bins: Vec::new(),
            features: Vec::new(),
        };
        assert!(files(&pkg).unwrap().is_empty(), "no public/ is no files");
        let public = dir.path().join("public");
        std::fs::create_dir_all(public.join(".well-known")).unwrap();
        std::fs::write(public.join("robots.txt"), "User-agent: *\n").unwrap();
        std::fs::write(public.join(".well-known/security.txt"), "x").unwrap();
        let found = files(&pkg).unwrap();
        assert_eq!(
            found.keys().collect::<Vec<_>>(),
            [".well-known/security.txt", "robots.txt"]
        );
        assert_eq!(found["robots.txt"], b"User-agent: *\n");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(public.join("robots.txt"), public.join("link.txt")).unwrap();
            let e = files(&pkg).unwrap_err();
            assert!(e.message.contains("symbolic link"), "{}", e.message);
        }
    }
}

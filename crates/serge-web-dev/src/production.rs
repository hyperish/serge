//! Builds in an isolated staging directory. Content-addressed files and pages
//! for a unique build are installed before the manifest is atomically replaced.
use crate::{BuildOptions, Bundle, Error, Package, Workspace};
use serge_core::css::{STYLESHEET_HEADER, STYLESHEET_ID};
use serge_web_ssr::{
    Pattern, SergeAsset, SergeBundleManifest, SergeRoute, VerifiedBundle, digest, media_type,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

/// The name `serge.css` has among the bundle's assets
/// (`/assets/<sha256>/serge.css`).
const STYLESHEET: &str = "serge.css";

fn failed(e: impl std::fmt::Display) -> Error {
    Error::new(format!("building production bundle: {e}"))
}

fn files(dir: &Path, relative: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> io::Result<()> {
    for entry in fs::read_dir(dir.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            files(dir, &path, out)?;
        } else if kind.is_file() {
            let name = path
                .to_str()
                .ok_or_else(|| io::Error::other("non-UTF-8 asset name"))?
                .replace('\\', "/");
            out.insert(name, fs::read(entry.path())?);
        } else {
            return Err(io::Error::other(
                "bundle entries must be files or directories",
            ));
        }
    }
    Ok(())
}

fn relative_path(from: &str, to: &str) -> String {
    let from = from.rsplit_once('/').map_or("", |p| p.0);
    let dirs: Vec<_> = from.split('/').filter(|p| !p.is_empty()).collect();
    let dest: Vec<_> = to.split('/').collect();
    let common = dirs.iter().zip(&dest).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; dirs.len() - common];
    parts.extend(&dest[common..]);
    parts.join("/")
}

// Resolve exact URL literals in HTML, ECMAScript imports/URL constructors,
// and CSS url(). Untouched external URLs keep their original origin.
fn references(source: &str, from: &str, to: &str) -> Vec<(String, String, String)> {
    let relative = relative_path(from, to);
    let mut found: Vec<(String, String, String)> = Vec::new();
    let push =
        |found: &mut Vec<(String, String, String)>, needle: &str, left: &str, right: &str| {
            if !found.iter().any(|(n, _, _)| n == needle) {
                found.push((needle.into(), left.into(), right.into()));
            }
        };
    let add = |found: &mut Vec<_>, left: &str, path: &str, right: &str| {
        let needle = format!("{left}{path}{right}");
        if source.contains(&needle) {
            push(found, &needle, left, right);
        }
    };
    for path in [format!("/{to}"), format!("./{relative}")] {
        for (left, right) in [("\"", "\""), ("'", "'"), ("url(", ")")] {
            add(&mut found, left, &path, right);
        }
    }
    // A bare relative path is a URL in CSS and manifests wherever it is
    // quoted. In script and markup any quoted string (a download name, a
    // key) could equal it, so there it counts only where a URL goes: after
    // a URL attribute or property (`src`, `href`, `poster`, `action`,
    // `formaction`, `data-*src`) and `=`, or as the first argument of a URL
    // API (`new URL`, `fetch`, workers, `import()`, `importScripts`,
    // `Audio`, `EventSource`, `serviceWorker.register`, CSS `url`).
    let lower = from.to_ascii_lowercase();
    if [".js", ".mjs", ".html"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        for q in ['"', '\''] {
            let quoted = format!("{q}{relative}{q}");
            for (at, _) in source.match_indices(&quoted) {
                if let Some(start) = url_position(&source[..at]) {
                    let needle = &source[start..at + quoted.len()];
                    push(&mut found, needle, &source[start..=at], &q.to_string());
                }
            }
        }
        add(&mut found, "url(", &relative, ")");
    } else {
        for (left, right) in [("\"", "\""), ("'", "'"), ("url(", ")")] {
            add(&mut found, left, &relative, right);
        }
    }
    found
}

/// Where the text before a quoted string makes it a URL, the byte offset at
/// which that context starts (the attribute, property or callee name).
fn url_position(before: &str) -> Option<usize> {
    let trimmed = before.trim_end();
    let (rest, call) = match trimmed.strip_suffix('=') {
        Some(rest) => (rest, false),
        None => (trimmed.strip_suffix('(')?, true),
    };
    let rest = rest.trim_end();
    let name_start = rest
        .char_indices()
        .rev()
        .take_while(|&(_, c)| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | '-'))
        .last()
        .map(|(i, _)| i)?;
    let name = &rest[name_start..];
    let ok = if call {
        let last = name.rsplit('.').next().unwrap_or(name);
        matches!(
            last,
            "URL"
                | "fetch"
                | "Worker"
                | "SharedWorker"
                | "import"
                | "importScripts"
                | "Audio"
                | "EventSource"
                | "url"
        ) || name.ends_with("serviceWorker.register")
    } else {
        let last = name.rsplit(['.', '-']).next().unwrap_or(name);
        matches!(
            last.to_ascii_lowercase().as_str(),
            "src" | "href" | "poster" | "action" | "formaction"
        )
    };
    ok.then_some(name_start)
}

struct Assets {
    raw: BTreeMap<String, Vec<u8>>,
    output: BTreeMap<String, SergeAsset>,
    active: HashSet<String>,
    stage: PathBuf,
}
impl Assets {
    fn rewrite(&mut self, source: &str, name: &str) -> Result<String, Error> {
        let mut out = source.to_owned();
        for dep in self.raw.keys().cloned().collect::<Vec<_>>() {
            let refs = references(source, name, &dep);
            if !refs.is_empty() {
                let url = self.write(&dep)?;
                for (needle, left, right) in refs {
                    out = out.replace(&needle, &format!("{left}{url}{right}"));
                }
            }
        }
        Ok(out)
    }

    fn write(&mut self, name: &str) -> Result<String, Error> {
        if let Some(asset) = self.output.get(name) {
            return Ok(asset.url.clone());
        }
        if !self.active.insert(name.to_owned()) {
            return Err(failed(format!(
                "cyclic asset URL imports at {name}; bundle the module cycle into a single entry"
            )));
        }
        let filename = name.rsplit('/').next().unwrap_or(name);
        let ct = media_type(name);
        let raw = self.raw.get(name).expect("enumerated asset");
        let bytes = if matches!(
            ct,
            "text/javascript" | "text/css" | "application/manifest+json"
        ) {
            let text = std::str::from_utf8(raw).map_err(failed)?.to_owned();
            self.rewrite(&text, name)?.into_bytes()
        } else {
            raw.clone()
        };
        let sha = digest(&bytes);
        let file = format!("assets/{sha}/{filename}");
        let path = self.stage.join(&file);
        fs::create_dir_all(path.parent().unwrap()).map_err(failed)?;
        fs::write(path, &bytes).map_err(failed)?;
        let url = format!("/{file}");
        self.output.insert(
            name.to_owned(),
            SergeAsset {
                url: url.clone(),
                file,
                media_type: ct.into(),
                bytes: bytes.len() as u64,
                sha256: sha,
            },
        );
        self.active.remove(name);
        Ok(url)
    }
}

fn strings(package: &Package, key: &str) -> Result<Vec<String>, Error> {
    let Some(value) = package.delivery.get(key) else {
        return Ok(Vec::new());
    };
    value
        .as_array()
        .ok_or_else(|| failed(format!("{key} must be an array of paths")))?
        .iter()
        .map(|s| {
            s.as_str()
                .map(str::to_owned)
                .ok_or_else(|| failed(format!("invalid {key} path")))
        })
        .collect()
}

fn export(
    binary: &Path,
    package: &Package,
    path: Option<&str>,
    work: &Path,
) -> Result<String, Error> {
    let file = tempfile::NamedTempFile::new_in(work).map_err(failed)?;
    let mut cmd = Command::new(binary);
    cmd.current_dir(&package.dir)
        .env("SERGE_EXPORT_OUTPUT", file.path())
        .env_remove("SERGE_EXPORT_PATH");
    if let Some(p) = path {
        cmd.env("SERGE_EXPORT_PATH", p);
    }
    if !cmd.status().map_err(failed)?.success() {
        return Err(failed("app page exporter failed"));
    }
    let content = fs::read_to_string(file.path()).map_err(failed)?;
    if content.is_empty() && path.is_none() {
        return Err(failed("app did not export its routes"));
    }
    Ok(content)
}

/// Builds the app's page exporter (`metadata.serge.export`), if it has one.
fn exporter(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
) -> Result<Option<PathBuf>, Error> {
    let Some(bin) = package.delivery.get("export") else {
        return Ok(None);
    };
    let bin = bin
        .as_str()
        .filter(|b| package.bins.iter().any(|n| n == b))
        .ok_or_else(|| failed("metadata.serge.export must name an app binary"))?;
    let mut cmd = Command::new("cargo");
    cmd.current_dir(&ws.root)
        .args(["build", "-p", &package.name, "--bin", bin]);
    if opts.release {
        cmd.arg("--release");
    }
    if !opts.features.is_empty() {
        cmd.arg("--features").arg(opts.features.join(","));
    }
    if !cmd.status().map_err(failed)?.success() {
        return Err(failed("could not build page exporter"));
    }
    Ok(Some(
        ws.target_dir
            .join(if opts.release { "release" } else { "debug" })
            .join(format!("{bin}{}", std::env::consts::EXE_SUFFIX)),
    ))
}

/// The app's `serge.css`, from its own serge: the exporter writes it when
/// asked with `SERGE_EXPORT_STYLE` and fails on a palette below WCAG AA. An
/// exporter of an older serge ignores the variable and writes its route
/// list; such an app injects its styles at run time.
fn stylesheet(binary: &Path, package: &Package, work: &Path) -> Result<Option<String>, Error> {
    let file = tempfile::NamedTempFile::new_in(work).map_err(failed)?;
    let status = Command::new(binary)
        .current_dir(&package.dir)
        .env("SERGE_EXPORT_OUTPUT", file.path())
        .env("SERGE_EXPORT_STYLE", "1")
        .env_remove("SERGE_EXPORT_PATH")
        .status()
        .map_err(failed)?;
    if !status.success() {
        return Err(failed(
            "the app's exporter could not write serge.css (its error is above)",
        ));
    }
    let css = fs::read_to_string(file.path()).map_err(failed)?;
    Ok(css.starts_with(STYLESHEET_HEADER).then_some(css))
}

fn routes(
    binary: Option<&Path>,
    package: &Package,
    stage: &Path,
    shell: &str,
    id: &str,
) -> Result<Vec<SergeRoute>, Error> {
    let ssg = strings(package, "ssg")?;
    let ssr = strings(package, "ssr")?;
    let shell_file = format!("pages/{id}/shell.html");
    fs::create_dir_all(stage.join("pages").join(id)).map_err(failed)?;
    fs::write(stage.join(&shell_file), shell).map_err(failed)?;
    let Some(binary) = binary else {
        if !ssg.is_empty() || !ssr.is_empty() {
            return Err(failed("ssg/ssr routes require the app's export binary"));
        }
        return Ok(vec![SergeRoute::Csr {
            pattern: "/".into(),
            file: shell_file,
        }]);
    };
    let declared: Vec<(String, bool)> =
        serde_json::from_str(&export(binary, package, None, stage)?).map_err(failed)?;
    let mut out = Vec::new();
    let mut matched = HashSet::new();
    for (pattern, protected) in &declared {
        let matcher = Pattern::parse(pattern).map_err(failed)?;
        let server_rendered = ssr.contains(pattern);
        let mut concrete = false;
        for path in ssg.iter().filter(|p| matcher.matches(p).is_some()) {
            if !matched.insert(path) {
                continue;
            }
            if *protected || server_rendered {
                return Err(failed(format!(
                    "cannot generate protected or SSR route {path} as static HTML"
                )));
            }
            let html = export(binary, package, Some(path), stage)?;
            let file = format!("pages/{id}/{}.html", out.len());
            let marker = "<div id=\"serge-root\"></div>";
            if !shell.contains(marker) {
                return Err(failed(
                    "the static page shell needs an empty serge-root div",
                ));
            }
            fs::write(
                stage.join(&file),
                shell.replacen(
                    marker,
                    &format!("<div id=\"serge-root\" data-serge-prerendered>{html}</div>"),
                    1,
                ),
            )
            .map_err(failed)?;
            out.push(SergeRoute::Ssg {
                pattern: path.clone(),
                file,
            });
            concrete |= path == pattern;
        }
        if !concrete {
            out.push(if server_rendered {
                SergeRoute::Ssr {
                    pattern: pattern.clone(),
                }
            } else {
                SergeRoute::Csr {
                    pattern: pattern.clone(),
                    file: shell_file.clone(),
                }
            });
        }
    }
    if ssg.iter().any(|p| !matched.contains(p))
        || ssr.iter().any(|p| !declared.iter().any(|r| &r.0 == p))
    {
        return Err(failed(
            "ssg or ssr contains a path without a matching app route",
        ));
    }
    Ok(out)
}

/// The mode a bundle file is created with on Unix: readable by a static
/// server running as another user. The process's umask can only narrow it.
/// A temporary file's own default, `0o600`, would stay after the rename.
#[cfg(unix)]
const FILE_MODE: u32 = 0o644;

fn atomic_file(path: &Path, data: &[u8]) -> Result<(), Error> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir).map_err(failed)?;
    // Only Unix sets a mode; elsewhere the builder is used as it is.
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut tmp = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.permissions(fs::Permissions::from_mode(FILE_MODE));
    }
    let mut tmp = tmp.tempfile_in(dir).map_err(failed)?;
    tmp.write_all(data).map_err(failed)?;
    tmp.persist(path).map_err(failed)?;
    Ok(())
}

/// Builds and verifies the production manifest, immutable assets and pages.
/// The previous manifest stays usable throughout a failed or concurrent build.
pub fn build_production(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
) -> Result<Bundle, Error> {
    let dir = opts
        .out_dir
        .clone()
        .unwrap_or_else(|| ws.target_dir.join("serge").join(&package.name));
    fs::create_dir_all(&dir).map_err(failed)?;
    let stage = tempfile::tempdir_in(&dir).map_err(failed)?;
    let raw = tempfile::tempdir_in(stage.path()).map_err(failed)?;
    let id = hyve::Ulid::new().to_string();
    crate::bundle::build_wasm(
        ws,
        package,
        &BuildOptions {
            out_dir: Some(raw.path().into()),
            ..opts.clone()
        },
        Some(&id),
    )?;
    let mut data = BTreeMap::new();
    files(raw.path(), Path::new(""), &mut data).map_err(failed)?;
    let mut template = String::from_utf8(
        data.remove("index.html")
            .ok_or_else(|| failed("missing index.html"))?,
    )
    .map_err(failed)?;
    let marker = "<script type=\"module\">";
    let mut index = 0;
    while let Some(start) = template.find(marker) {
        let body = start + marker.len();
        let end = template[body..]
            .find("</script>")
            .map(|i| i + body)
            .ok_or_else(|| failed("unclosed module script in app shell"))?;
        let name = format!("serge-bootstrap-{index}.mjs");
        if data
            .insert(name.clone(), template.as_bytes()[body..end].to_vec())
            .is_some()
        {
            return Err(failed("bootstrap filename collides with a web asset"));
        }
        template.replace_range(
            start..end + "</script>".len(),
            &format!("<script type=\"module\" src=\"/{name}\"></script>"),
        );
        index += 1;
    }
    data.retain(|name, _| !name.to_ascii_lowercase().ends_with(".html"));
    let binary = exporter(ws, package, opts)?;
    let style = match &binary {
        Some(b) => stylesheet(b, package, stage.path())?,
        None => None,
    };
    if let Some(css) = style
        && data.insert(STYLESHEET.into(), css.into_bytes()).is_some()
    {
        return Err(failed("serge.css collides with a web asset"));
    }
    let mut assets = Assets {
        raw: data,
        output: BTreeMap::new(),
        active: HashSet::new(),
        stage: stage.path().into(),
    };
    for name in assets.raw.keys().cloned().collect::<Vec<_>>() {
        assets.write(&name)?;
    }
    let mut shell = assets.rewrite(&template, "index.html")?;
    if !shell.contains("</head>") {
        return Err(failed("index.html needs a head element"));
    }
    // Every page links the app's stylesheet, so it has its theme and widget
    // styles before any script runs; `color-scheme` lets the browser paint
    // the OS's light or dark canvas before the stylesheet arrives.
    let mut head = String::new();
    if !shell.contains("name=\"color-scheme\"") {
        head.push_str("<meta name=\"color-scheme\" content=\"light dark\">\n");
    }
    if let Some(css) = assets.output.get(STYLESHEET) {
        head.push_str(&format!(
            "<link rel=\"stylesheet\" id=\"{STYLESHEET_ID}\" href=\"{}\">\n",
            css.url
        ));
    }
    shell = shell.replacen(
        "</head>",
        &format!("{head}<meta name=\"serge-build\" content=\"{id}\">\n</head>"),
        1,
    );
    let routes = routes(binary.as_deref(), package, stage.path(), &shell, &id)?;
    let m = SergeBundleManifest {
        version: 1,
        build_id: id,
        assets: assets.output.into_values().collect(),
        routes,
    };
    let json = serde_json::to_vec_pretty(&m).map_err(failed)?;
    fs::write(stage.path().join("serge-bundle.json"), &json).map_err(failed)?;
    let checked = VerifiedBundle::open(
        stage.path(),
        &["/v1", "/health", "/metrics", "/openapi.json"],
    )
    .map_err(failed)?;
    for a in &m.assets {
        atomic_file(&dir.join(&a.file), &checked.assets[&a.url])?;
    }
    for (file, data) in &checked.pages {
        atomic_file(&dir.join(file), data)?;
    }
    if !opts.release {
        // Keep the loose debug files used by existing local tools.
        for (file, bytes) in &assets.raw {
            atomic_file(&dir.join(file), bytes)?;
        }
    }
    let index = m
        .routes
        .iter()
        .find(|r| r.pattern() == "/")
        .and_then(SergeRoute::file)
        .and_then(|f| checked.pages.get(f));
    atomic_file(
        &dir.join("index.html"),
        index.map_or(shell.as_bytes(), |b| b.as_ref()),
    )?;
    atomic_file(&dir.join("serge-bundle.json"), &json)?;
    Ok(Bundle { dir })
}

#[cfg(test)]
mod reference_tests {
    use super::references;

    fn needles(source: &str, from: &str, to: &str) -> Vec<String> {
        references(source, from, to)
            .into_iter()
            .map(|(n, _, _)| n)
            .collect()
    }

    #[test]
    fn bare_paths_in_script_and_markup_count_only_where_a_url_goes() {
        let js = r#"a.download = "logo.png"; if (name == "logo.png") {} const u = new URL('logo.png', import.meta.url); img.src="logo.png"; el.src = "logo.png"; fetch( "logo.png" ); new Worker("logo.png"); navigator.serviceWorker.register('logo.png'); log("logo.png");"#;
        assert_eq!(
            needles(js, "app.js", "logo.png"),
            [
                "img.src=\"logo.png\"",
                "el.src = \"logo.png\"",
                "fetch( \"logo.png\"",
                "Worker(\"logo.png\"",
                "URL('logo.png'",
                "navigator.serviceWorker.register('logo.png'",
            ]
        );
        let html = r#"<img src="logo.png"><meta name="k" content="logo.png"><a href = 'logo.png'><img data-src="logo.png">"#;
        assert_eq!(
            needles(html, "index.html", "logo.png"),
            [
                "src=\"logo.png\"",
                "data-src=\"logo.png\"",
                "href = 'logo.png'"
            ]
        );
        // Explicit forms stay references anywhere.
        assert_eq!(
            needles(r#"x = "./logo.png""#, "app.js", "logo.png"),
            ["\"./logo.png\""]
        );
        assert_eq!(
            needles(r#"x = "/logo.png""#, "app.js", "logo.png"),
            ["\"/logo.png\""]
        );
    }

    #[test]
    fn bare_paths_in_styles_and_manifests_stay_references() {
        let css = r#"@import "theme.css"; .a { background: url(theme.css) }"#;
        assert_eq!(
            needles(css, "app.css", "theme.css"),
            ["\"theme.css\"", "url(theme.css)"]
        );
        let manifest = r#"{"icons":[{"src":"icon.png"}]}"#;
        assert_eq!(
            needles(manifest, "app.webmanifest", "icon.png"),
            ["\"icon.png\""]
        );
    }
}

#[cfg(all(test, unix))]
mod file_mode_tests {
    use super::{FILE_MODE, atomic_file};
    use std::fs::{self, OpenOptions};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    /// A bundle file gets the mode any file created with `0o644` gets under
    /// this process's umask (`0644` under the usual `022`), not a temporary
    /// file's `0600`, also when it replaces an older file.
    #[test]
    fn bundle_files_are_readable_by_other_users_as_the_umask_allows() {
        let dir = tempfile::tempdir().unwrap();
        let reference = dir.path().join("reference");
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(&reference)
            .unwrap();
        let expected = fs::metadata(&reference).unwrap().permissions().mode() & 0o777;
        let page = dir.path().join("pages/build/0.html");
        for content in ["<p>first</p>", "<p>second</p>"] {
            atomic_file(&page, content.as_bytes()).unwrap();
            assert_eq!(fs::read_to_string(&page).unwrap(), content);
            let mode = fs::metadata(&page).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, expected, "{mode:o} != {expected:o}");
        }
    }
}

#[cfg(test)]
mod asset_tests {
    use super::{Assets, BTreeMap, HashSet, fs};

    /// The written script carries each dependency's hashed URL where a URL
    /// goes and leaves the same path elsewhere as it was.
    #[test]
    fn scripts_are_written_with_hashed_urls_in_url_positions() {
        let stage = tempfile::tempdir().unwrap();
        let script = r#"fetch( "data.json"); new Worker("worker.js"); el.src = "logo.png"; const u = new URL('logo.png', import.meta.url); const name = "logo.png"; a.download = "data.json";"#;
        let mut assets = Assets {
            raw: BTreeMap::from([
                ("app.js".to_owned(), script.as_bytes().to_vec()),
                ("data.json".to_owned(), b"{}".to_vec()),
                ("worker.js".to_owned(), b"postMessage(1)".to_vec()),
                ("logo.png".to_owned(), vec![0x89, b'P', b'N', b'G']),
            ]),
            output: BTreeMap::new(),
            active: HashSet::new(),
            stage: stage.path().into(),
        };
        let url = assets.write("app.js").unwrap();
        let written = fs::read_to_string(stage.path().join(&url[1..])).unwrap();
        let [data, worker, logo] = ["data.json", "worker.js", "logo.png"].map(|n| {
            let asset = assets.output.get(n);
            asset
                .unwrap_or_else(|| panic!("{n} was not rewritten: {written}"))
                .url
                .clone()
        });
        for u in [&data, &worker, &logo] {
            assert!(u.starts_with("/assets/"), "{u}");
        }
        assert_eq!(
            written,
            format!(
                r#"fetch( "{data}"); new Worker("{worker}"); el.src = "{logo}"; const u = new URL('{logo}', import.meta.url); const name = "logo.png"; a.download = "data.json";"#
            )
        );
    }
}

//! Builds in an isolated staging directory. Content-addressed files and pages
//! for a unique build are installed before the manifest is atomically replaced.
use crate::exporter::{Exported as Answer, Exporter};
use crate::pages;
use crate::{BuildOptions, Bundle, Error, Package, Workspace};
use serge_router::Delivery;
use serge_web_ssr::export::{self, ExportRequest, ExportResult};
use serge_web_ssr::{
    Pattern, SergeAsset, SergeBundleManifest, SergeRoute, VerifiedBundle, digest, media_type,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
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

/// The first address `/assets/<sha256>/..` in a page or the program that
/// the bundle has no file for: a `web_asset!` of another crate, whose `web/`
/// folder no build ships. An address on another server (`https://cdn..`) is
/// not ours, but one on the site's own `origin` is.
fn missing_asset(bytes: &[u8], origin: Option<&str>, shipped: &HashSet<&str>) -> Option<String> {
    const START: &[u8] = b"/assets/";
    let mut at = 0;
    while let Some(i) = bytes[at..].windows(START.len()).position(|w| w == START) {
        let start = at + i;
        let hash = start + START.len();
        at = hash;
        let Some(sha) = bytes.get(hash..hash + 64) else {
            break;
        };
        if !sha.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            || bytes.get(hash + 64) != Some(&b'/')
        {
            continue;
        }
        let sha = std::str::from_utf8(sha).expect("ASCII");
        if shipped.contains(sha) {
            continue;
        }
        let host = |b: &u8| b.is_ascii_alphanumeric() || b":/._-".contains(b);
        let before = &bytes[start.saturating_sub(256)..start];
        let run = before.iter().rev().take_while(|b| host(b)).count();
        let before = &before[before.len() - run..];
        if before.windows(3).any(|w| w == b"://")
            && !origin.is_some_and(|o| before.ends_with(o.as_bytes()))
        {
            continue;
        }
        let name = |b: &&u8| b.is_ascii_alphanumeric() || b"._~-".contains(b);
        let rest = bytes[hash + 65..].iter().take(80).take_while(name);
        let name: String = rest.map(|b| char::from(*b)).collect();
        return Some(format!("/assets/{sha}/{name}"));
    }
    None
}

/// Fails when one of `files` (the pages and the program) shows a
/// `web_asset!` the bundle does not have.
fn check_assets<'a>(
    package: &Package,
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    assets: &[SergeAsset],
    origin: Option<&str>,
) -> Result<(), Error> {
    let shipped: HashSet<&str> = assets.iter().map(|a| a.sha256.as_str()).collect();
    for (file, bytes) in files {
        if let Some(url) = missing_asset(bytes, origin, &shipped) {
            return Err(failed(format!("{file} names {url}, which is not in the bundle")).hint(
                format!(
                    "`web_asset!` takes files of the app's own `web/` folder ({}/web): move the file there and pass the `WebAsset` to the crate that shows it",
                    package.name
                ),
            ));
        }
    }
    Ok(())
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

/// What [`routes`] gives the bundle.
struct Exported {
    routes: Vec<SergeRoute>,
    /// The export v2 result, when the app speaks it.
    result: Option<ExportResult>,
    /// The files its exporter generated, written to the stage.
    assets: Vec<SergeAsset>,
    /// The not-found page's document (a static site's `404.html`).
    not_found: Option<String>,
    /// The shell as the pages have it: linking `serge.css` when the app
    /// gave one.
    shell: String,
}

/// The bundle's routes, from the app's exporter
/// (`docs/03-adapters-and-pipeline.md` §3.2, §3.3), with the pages written
/// to `stage`; the export v2 result when the app speaks it, and the files
/// its exporter generated.
fn routes(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    stage: &Path,
    shell: &str,
    id: &str,
) -> Result<Exported, Error> {
    let ssg = strings(package, "ssg")?;
    let ssr = strings(package, "ssr")?;
    let site = crate::site::site(package)?;
    let shell_file = format!("pages/{id}/shell.html");
    fs::create_dir_all(stage.join("pages").join(id)).map_err(failed)?;
    let required = !ssg.is_empty() || !ssr.is_empty() || site.is_some();
    let needs_exporter = || {
        failed("ssg/ssr routes and a static site need the app's page exporter").hint(
            "add `serge::exporter!(app);` to the app's library, or name an executable with `[package.metadata.serge] export = \"<executable>\"`",
        )
    };
    let only_shell = |stage: &Path| -> Result<_, Error> {
        fs::write(stage.join(&shell_file), shell).map_err(failed)?;
        Ok(Exported {
            routes: vec![SergeRoute::Csr {
                pattern: "/".into(),
                file: shell_file.clone(),
            }],
            result: None,
            assets: Vec::new(),
            not_found: None,
            shell: shell.to_owned(),
        })
    };
    let Some(exporter) = crate::exporter::find(ws, package, opts, required)? else {
        if required {
            return Err(needs_exporter());
        }
        return only_shell(stage);
    };
    let generated = tempfile::tempdir_in(stage).map_err(failed)?;
    let request = ExportRequest {
        version: export::VERSION,
        ssg: ssg.clone(),
        ssr: ssr.clone(),
        origin: site.as_ref().map(|s| s.origin.clone()),
        assets_dir: generated.path().to_str().map(str::to_owned),
        trailing_slash: site.as_ref().is_some_and(|s| s.trailing_slash),
    };
    match exporter.run(package, &request, stage)? {
        None if required => Err(needs_exporter()),
        None => only_shell(stage),
        Some(Answer::V1(declared)) => {
            fs::write(stage.join(&shell_file), shell).map_err(failed)?;
            let routes = v1_routes(&exporter, package, &declared, &ssg, &ssr, stage, shell, id)?;
            Ok(Exported {
                routes,
                result: None,
                assets: Vec::new(),
                not_found: None,
                shell: shell.to_owned(),
            })
        }
        Some(Answer::V2(result)) => {
            // Every page links the app's `serge.css`, so it has its theme
            // and widget styles before any script runs, and a `static` page
            // has them with none (docs/03-adapters-and-pipeline.md §1.1).
            let sheet = stylesheet_asset(&result, stage)?;
            let shell = match &sheet {
                Some(sheet) => pages::link_stylesheet(shell, &sheet.url),
                None => shell.to_owned(),
            };
            let shell = shell.as_str();
            let listed = pages::listed_block(&result.routes);
            fs::write(
                stage.join(&shell_file),
                pages::app_shell(shell, listed.as_deref()),
            )
            .map_err(failed)?;
            let mut out = Vec::new();
            for route in &result.routes {
                if route.ssr {
                    out.push(SergeRoute::Ssr {
                        pattern: route.pattern.clone(),
                    });
                    continue;
                }
                if route.delivery == Delivery::Csr {
                    out.push(SergeRoute::Csr {
                        pattern: route.pattern.clone(),
                        file: shell_file.clone(),
                    });
                    continue;
                }
                if route.guarded {
                    return Err(failed(format!(
                        "cannot generate protected route {} as static HTML",
                        route.pattern
                    )));
                }
                for path in &route.paths {
                    let page = result
                        .pages
                        .iter()
                        .find(|p| p.path.as_deref() == Some(path))
                        .ok_or_else(|| failed(format!("the app exported no page for {path}")))?;
                    let file = format!("pages/{id}/{}.html", out.len());
                    let html = pages::document(shell, page, route.delivery, listed.as_deref())?;
                    fs::write(stage.join(&file), html).map_err(failed)?;
                    out.push(SergeRoute::Ssg {
                        pattern: path.clone(),
                        file,
                    });
                }
            }
            let mut assets = generated_assets(&result, generated.path(), stage)?;
            assets.extend(sheet);
            // Hydrated unless the app made it static: the client draws the
            // same not-found screen at any unknown address.
            let not_found = match result.pages.iter().find(|p| p.path.is_none()) {
                Some(page) => {
                    let delivery = match result.not_found {
                        Delivery::Static => Delivery::Static,
                        _ => Delivery::Hydrate,
                    };
                    Some(pages::document(shell, page, delivery, listed.as_deref())?)
                }
                None => None,
            };
            Ok(Exported {
                routes: out,
                result: Some(result),
                assets,
                not_found,
                shell: shell.to_owned(),
            })
        }
    }
}

/// The app's `serge.css` from its v2 answer, written to the stage as a
/// hashed asset. The app's own serge makes it, so its kind rules match the
/// app's widgets whatever serge built this `hyve-serge`. An answer without
/// one (and export v1) leaves the runtime to inject it.
fn stylesheet_asset(result: &ExportResult, stage: &Path) -> Result<Option<SergeAsset>, Error> {
    let Some(css) = result.stylesheet.as_deref().filter(|c| !c.is_empty()) else {
        return Ok(None);
    };
    let bytes = css.as_bytes();
    let sha256 = digest(bytes);
    let file = format!("assets/{sha256}/{STYLESHEET}");
    let path = stage.join(&file);
    fs::create_dir_all(path.parent().unwrap()).map_err(failed)?;
    fs::write(&path, bytes).map_err(failed)?;
    Ok(Some(SergeAsset {
        url: format!("/{file}"),
        file,
        media_type: media_type(STYLESHEET).into(),
        bytes: bytes.len() as u64,
        sha256,
    }))
}

/// Export v1, for an app built against an older serge: SSG for the Cargo
/// `ssg` paths, one exporter process per path; a pattern whose own path is
/// not listed is also served as CSR (or SSR).
#[allow(clippy::too_many_arguments)]
fn v1_routes(
    exporter: &Exporter,
    package: &Package,
    declared: &[(String, bool)],
    ssg: &[String],
    ssr: &[String],
    stage: &Path,
    shell: &str,
    id: &str,
) -> Result<Vec<SergeRoute>, Error> {
    let shell_file = format!("pages/{id}/shell.html");
    let mut out = Vec::new();
    let mut matched = HashSet::new();
    for (pattern, protected) in declared {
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
            let html = exporter.v1_page(package, path, stage)?;
            let file = format!("pages/{id}/{}.html", out.len());
            fs::write(stage.join(&file), pages::fill_root(shell, &html, true)?).map_err(failed)?;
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

/// The files the exporter generated (the asset channel of export v2),
/// checked against their declared hashes and written to the stage as
/// hashed assets.
fn generated_assets(
    result: &ExportResult,
    generated: &Path,
    stage: &Path,
) -> Result<Vec<SergeAsset>, Error> {
    let mut out: Vec<SergeAsset> = Vec::new();
    for a in &result.assets {
        let plain = |s: &str| {
            !s.is_empty()
                && !matches!(s, "." | "..")
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
        };
        if !plain(&a.name) || !plain(&a.file) || a.media_type != media_type(&a.name) {
            return Err(failed(format!("invalid exported asset {}", a.name)));
        }
        let bytes = fs::read(generated.join(&a.file)).map_err(failed)?;
        if digest(&bytes) != a.sha256 {
            return Err(failed(format!(
                "the exported asset {} does not have the hash it declares",
                a.name
            )));
        }
        let url = a.url();
        if out.iter().any(|o| o.url == url) {
            continue;
        }
        let file = url[1..].to_owned();
        let path = stage.join(&file);
        fs::create_dir_all(path.parent().unwrap()).map_err(failed)?;
        fs::write(&path, &bytes).map_err(failed)?;
        out.push(SergeAsset {
            url,
            file,
            media_type: a.media_type.clone(),
            bytes: bytes.len() as u64,
            sha256: a.sha256.clone(),
        });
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
    // Before the long part: a missing program is known now.
    let searched = crate::site::site(package)?.is_some_and(|s| s.search);
    let pagefind = searched
        .then(|| crate::tools::Tools::from_env().pagefind())
        .transpose()?;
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
    // `color-scheme` lets the browser paint the OS's light or dark canvas
    // before `serge.css` arrives.
    let scheme = if shell.contains("name=\"color-scheme\"") {
        ""
    } else {
        "<meta name=\"color-scheme\" content=\"light dark\">\n"
    };
    shell = shell.replacen(
        "</head>",
        &format!("{scheme}<meta name=\"serge-build\" content=\"{id}\">\n</head>"),
        1,
    );
    // `public/` goes to the root as it is (docs/03-adapters-and-pipeline.md
    // §3.5). Its `favicon.ico` answers the browser, so no page needs the
    // shell's empty icon (§3.4).
    let public = crate::public::files(package)?;
    if public.contains_key("favicon.ico") {
        shell = pages::drop_empty_icon(&shell);
    }
    let Exported {
        routes,
        result: exported,
        assets: generated,
        not_found,
        shell,
    } = routes(ws, package, opts, stage.path(), &shell, &id)?;
    // Checked before anything is written.
    crate::public::check(
        &public,
        routes
            .iter()
            .filter(|r| r.file().is_some() && !r.pattern().contains('{'))
            .map(SergeRoute::pattern),
    )?;
    let mut all_assets: Vec<SergeAsset> = assets.output.into_values().collect();
    for a in generated {
        if !all_assets.iter().any(|o| o.url == a.url) {
            all_assets.push(a);
        }
    }
    let m = SergeBundleManifest {
        version: 1,
        build_id: id,
        assets: all_assets,
        routes,
    };
    let json = serde_json::to_vec_pretty(&m).map_err(failed)?;
    fs::write(stage.path().join("serge-bundle.json"), &json).map_err(failed)?;
    let checked = VerifiedBundle::open(
        stage.path(),
        &["/v1", "/health", "/metrics", "/openapi.json"],
    )
    .map_err(failed)?;
    let site = crate::site::site(package)?;
    let pages = checked.pages.iter().map(|(n, b)| (n.as_str(), &b[..]));
    let program = assets.raw.iter().filter(|(n, _)| n.ends_with(".wasm"));
    check_assets(
        package,
        pages
            .chain(program.map(|(n, b)| (n.as_str(), &b[..])))
            .chain(not_found.iter().map(|h| ("404.html", h.as_bytes()))),
        &m.assets,
        site.as_ref().map(|s| s.origin.as_str()),
    )?;
    for a in &m.assets {
        atomic_file(&dir.join(&a.file), &checked.assets[&a.url])?;
    }
    for (file, data) in &checked.pages {
        atomic_file(&dir.join(file), data)?;
    }
    for (name, bytes) in &public {
        atomic_file(&dir.join(name), bytes)?;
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
    let site = match (site, exported) {
        (Some(site), Some(result)) => {
            let out = opts
                .site_dir
                .clone()
                .unwrap_or_else(|| ws.target_dir.join("serge-site").join(&package.name));
            let not_found =
                not_found.ok_or_else(|| failed("the app exported no not-found page"))?;
            let files = crate::static_site::files(&crate::static_site::Input {
                package: &package.name,
                site: &site,
                bundle: &checked,
                result: &result,
                not_found: &not_found,
                public: &public,
            })?;
            crate::static_site::write(&out, &files, |dir| match &pagefind {
                Some(program) => crate::static_site::index(program, dir),
                None => Ok(()),
            })?;
            Some(out)
        }
        (Some(_), None) => {
            eprintln!(
                "hyve-serge: `{}` answers page export v1 (an older serge), which has no per-page head, status or redirects; the bundle is built, the static site is not",
                package.name
            );
            None
        }
        (None, _) => None,
    };
    Ok(Bundle { dir, site })
}

#[cfg(test)]
mod web_asset_tests {
    use super::{HashSet, missing_asset};

    #[test]
    fn an_address_without_a_file_is_found() {
        let (here, gone) = ("a".repeat(64), "b".repeat(64));
        let shipped = HashSet::from([here.as_str()]);
        let find = |text: String| missing_asset(text.as_bytes(), Some("https://a.dev"), &shipped);
        assert_eq!(find(format!("<img src=\"/assets/{here}/a.png\">")), None);
        assert_eq!(
            find(format!("/assets/{here}/a.png/assets/{gone}/b.png\"")),
            Some(format!("/assets/{gone}/b.png"))
        );
        // The site's own address is ours, another server's is not.
        assert!(find(format!("\"https://a.dev/assets/{gone}/og.png\"")).is_some());
        assert_eq!(
            find(format!("\"https://cdn.dev/x/assets/{gone}/og.png\"")),
            None
        );
        // Not an address by hash.
        assert_eq!(find("/assets/logo.png /assets/".into()), None);
        assert_eq!(find(format!("/assets/{gone}")), None);
    }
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

#[cfg(all(test, unix))]
mod v1_tests {
    use super::*;
    use crate::exporter::tests::{V1_APP, package, stub};

    const SHELL: &str = "<html><head></head><body><div id=\"serge-root\"></div></body></html>";

    fn declared() -> Vec<(String, bool)> {
        vec![
            ("/".into(), false),
            ("/docs/{page}".into(), false),
            ("/admin".into(), true),
        ]
    }

    /// An app on an older serge still gets its `ssg` paths prerendered, and
    /// its other routes served from the shell.
    #[test]
    fn export_v1_prerenders_the_ssg_paths() {
        let dir = tempfile::tempdir().unwrap();
        let exporter = stub(dir.path(), V1_APP);
        let package = package(dir.path());
        fs::create_dir_all(dir.path().join("pages/id")).unwrap();
        let ssg = ["/".to_owned(), "/docs/a".to_owned()];
        let routes = v1_routes(
            &exporter,
            &package,
            &declared(),
            &ssg,
            &[],
            dir.path(),
            SHELL,
            "id",
        )
        .unwrap();
        let kinds: Vec<_> = routes
            .iter()
            .map(|r| match r {
                SergeRoute::Ssg { pattern, .. } => format!("ssg {pattern}"),
                SergeRoute::Csr { pattern, .. } => format!("csr {pattern}"),
                SergeRoute::Ssr { pattern } => format!("ssr {pattern}"),
            })
            .collect();
        assert_eq!(
            kinds,
            ["ssg /", "ssg /docs/a", "csr /docs/{page}", "csr /admin"]
        );
        let page = fs::read_to_string(dir.path().join(routes[1].file().unwrap())).unwrap();
        assert!(
            page.contains(
                "<div id=\"serge-root\" data-serge-prerendered><p>page /docs/a</p></div>"
            ),
            "{page}"
        );
    }

    #[test]
    fn export_v1_refuses_a_protected_ssg_path() {
        let dir = tempfile::tempdir().unwrap();
        let exporter = stub(dir.path(), V1_APP);
        fs::create_dir_all(dir.path().join("pages/id")).unwrap();
        let e = v1_routes(
            &exporter,
            &package(dir.path()),
            &declared(),
            &["/admin".to_owned()],
            &[],
            dir.path(),
            SHELL,
            "id",
        )
        .unwrap_err();
        assert!(e.to_string().contains("protected"), "{e}");
    }
}

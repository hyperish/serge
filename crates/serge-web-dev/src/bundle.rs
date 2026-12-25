//! Building a web bundle: `cargo build --target wasm32-unknown-unknown`,
//! then `wasm-bindgen --target web`, then `index.html` and the app's
//! `web/` assets.

use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use crate::tools::{TARGET, Tools};
use crate::{Error, Package, Workspace};

/// How to build.
#[derive(Clone, Debug, Default)]
pub struct BuildOptions {
    /// `--release`.
    pub release: bool,
    /// Cargo features to enable.
    pub features: Vec<String>,
    /// Where to write the bundle (default `target/serge/<package>`).
    pub out_dir: Option<PathBuf>,
    /// An executable that loads an app's library exporter
    /// (`serge::exporter!`) when run as `<it> __serge-export <library>
    /// <request> <output>` ([`crate::run_library_exporter`]); `hyve-serge`
    /// passes itself. Without one, an app needs an `export` executable to
    /// export its pages.
    pub export_host: Option<PathBuf>,
    /// Where to write the static site of an app with a `site` table
    /// (default `target/serge-site/<package>`, §3.6).
    pub site_dir: Option<PathBuf>,
}

/// A built bundle.
#[derive(Clone, Debug)]
pub struct Bundle {
    /// The directory to serve.
    pub dir: PathBuf,
    /// The static site folder, for an app with a `site` table
    /// (`docs/03-adapters-and-pipeline.md` §3.6).
    pub site: Option<PathBuf>,
}

const INDEX: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>{title}</title>
<link rel="icon" href="data:,">
</head>
<body>
<div id="serge-root"></div>
<script type="module">
import init from "/app.js";
init({ module_or_path: "/app_bg.wasm" });
</script>
</body>
</html>
"#;

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        // `.gitignore`, `.DS_Store`: about the folder, not files of the app.
        if e.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let target = to.join(e.file_name());
        if e.file_type()?.is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "symbolic link in web assets",
            ));
        }
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Builds `package` for the browser.
pub fn build_web(ws: &Workspace, package: &Package, opts: &BuildOptions) -> Result<Bundle, Error> {
    build_wasm(ws, package, opts, None)
}

pub(crate) fn build_wasm(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    build_id: Option<&str>,
) -> Result<Bundle, Error> {
    let wasm = compile(ws, package, opts, build_id, None)?;
    bundle(ws, package, opts, build_id, &wasm)
}

/// Compiles the app's library for the browser; returns the wasm. With
/// `host`, the target of this computer, the same `cargo build` also builds
/// the library for it, which exports the app's pages: Cargo compiles the two
/// side by side, where two runs would wait for each other.
pub(crate) fn compile(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    build_id: Option<&str>,
    host: Option<&str>,
) -> Result<PathBuf, Error> {
    let lib = package.lib_name.as_deref().filter(|_| package.cdylib).ok_or_else(|| {
        Error::new(format!("`{}` has no `cdylib` library to run in the browser", package.name))
            .hint("add `[lib] crate-type = [\"cdylib\", \"rlib\"]` and a `#[wasm_bindgen(start)]` function")
    })?;

    Tools::from_env().ensure_target(&ws.root)?;
    let mut cargo = Command::new("cargo");
    cargo
        .args(["build", "--lib", "--target", TARGET, "-p", &package.name])
        .current_dir(&ws.root);
    if let Some(host) = host {
        cargo.args(["--target", host]);
    }
    if let Some(id) = build_id {
        cargo.env("SERGE_BUILD_ID", id);
    } else {
        cargo.env_remove("SERGE_BUILD_ID");
    }
    if opts.release {
        cargo.arg("--release");
    }
    if !opts.features.is_empty() {
        cargo.arg("--features").arg(opts.features.join(","));
    }
    // A terminal keeps Cargo's own output, with its progress.
    let status = if host.is_some() && !std::io::stderr().is_terminal() {
        said_once(&mut cargo)
    } else {
        cargo.status()
    };
    let status = status.map_err(|e| Error::new(format!("could not run cargo: {e}")))?;
    if !status.success() {
        return Err(Error::new(format!(
            "building `{}` for the web{} failed",
            package.name,
            host.map_or("", |_| " and, to export its pages, for this computer")
        ))
        .hint(format!(
            "is the target installed? `rustup target add {TARGET}`"
        )));
    }
    Ok(ws
        .target_dir
        .join(TARGET)
        .join(if opts.release { "release" } else { "debug" })
        .join(format!("{lib}.wasm")))
}

/// Runs a `cargo` that builds for two targets, without what it says twice.
fn said_once(cargo: &mut Command) -> std::io::Result<ExitStatus> {
    let mut child = cargo.stderr(Stdio::piped()).spawn()?;
    if let Some(said) = child.stderr.take() {
        without_repeats(BufReader::new(said), &mut std::io::stderr())?;
    }
    child.wait()
}

/// Copies what Cargo says, leaving out a build script's failure it has said
/// already. An app's build script runs for each target, so a mistake in a
/// page of `content/` fails both the same way. Cargo itself says an error of
/// the compiler once.
fn without_repeats(mut from: impl BufRead, to: &mut impl Write) -> std::io::Result<()> {
    const FAILED: &[u8] = b"failed to run custom build command";
    let mut failures: Vec<Vec<u8>> = Vec::new();
    let mut failure: Option<Vec<u8>> = None;
    loop {
        let mut line = Vec::new();
        let end = from.read_until(b'\n', &mut line)? == 0;
        // Its causes and what the script printed are indented below it.
        let below =
            matches!(line.first(), Some(b' ' | b'\n' | b'\r')) || line.starts_with(b"Caused by:");
        if let Some(failure) = failure.as_mut().filter(|_| below) {
            failure.extend(line);
            continue;
        }
        if let Some(failure) = failure.take()
            && !failures.contains(&failure)
        {
            to.write_all(&failure)?;
            failures.push(failure);
        }
        if end {
            return to.flush();
        }
        if line.windows(FAILED.len()).any(|w| w == FAILED) {
            failure = Some(line);
        } else {
            to.write_all(&line)?;
        }
    }
}

/// The bundle of a compiled `wasm`: its bindings, the page and the app's
/// files.
pub(crate) fn bundle(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    build_id: Option<&str>,
    wasm: &Path,
) -> Result<Bundle, Error> {
    // 1. JS bindings, with the exact wasm-bindgen of the lockfile.
    let wasm_bindgen = Tools::from_env().wasm_bindgen(ws.locked_wasm_bindgen().as_deref())?;
    let dir = opts
        .out_dir
        .clone()
        .unwrap_or_else(|| ws.target_dir.join("serge").join(&package.name));
    std::fs::create_dir_all(&dir).map_err(|e| Error::new(format!("{}: {e}", dir.display())))?;
    let status = Command::new(&wasm_bindgen)
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--out-name",
            "app",
            "--out-dir",
        ])
        .arg(&dir)
        .arg(wasm)
        .status()
        .map_err(|e| Error::new(format!("could not run wasm-bindgen: {e}")))?;
    if !status.success() {
        return Err(Error::new("wasm-bindgen failed"));
    }

    // 2. The page and assets: the app's `web/` folder wins.
    let web = package.dir.join("web");
    let public = crate::public::files(package)?;
    crate::public::check(&public, [])?;
    crate::public::check_web(&public, &web)?;
    if web.is_dir() {
        copy_dir(&web, &dir).map_err(|e| Error::new(format!("copying {}: {e}", web.display())))?;
    }
    // 3. `public/` at its own addresses, for the dev server (a production
    // build writes them itself, unhashed, next to its pages).
    if build_id.is_none() {
        for (name, bytes) in &public {
            let path = dir.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| Error::new(format!("{}: {e}", parent.display())))?;
            }
            std::fs::write(&path, bytes)
                .map_err(|e| Error::new(format!("writing {}: {e}", path.display())))?;
        }
    }
    if !web.join("index.html").is_file() {
        std::fs::write(
            dir.join("index.html"),
            INDEX.replace("{title}", &package.name),
        )
        .map_err(|e| Error::new(format!("writing index.html: {e}")))?;
    }
    Ok(Bundle { dir, site: None })
}

#[cfg(test)]
mod tests {
    use super::without_repeats;

    #[test]
    fn a_build_script_that_fails_for_both_targets_is_said_once() {
        let failure = |why: &str| {
            format!(
                "error: failed to run custom build command for `site v0.1.0 (/w/site)`\n\nCaused by:\n  process didn't exit successfully: `/w/target/debug/build/site/build_script_build` (exit status: 1)\n  --- stderr\n  Error: {why}\n"
            )
        };
        let waiting = "warning: build failed, waiting for other jobs to finish...\n";
        let said = |text: &str| {
            let mut out = Vec::new();
            without_repeats(text.as_bytes(), &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        let (one, other) = (failure("a level 1 heading"), failure("no title"));
        let start = "   Compiling site v0.1.0 (/w/site)\n";
        assert_eq!(
            said(&format!("{start}{one}{waiting}{one}")),
            format!("{start}{one}{waiting}")
        );
        // Two different failures, and lines that only look alike, stay.
        for all in [
            format!("{one}{waiting}{other}"),
            format!("{start}{start}{waiting}"),
            "no line end".to_owned(),
        ] {
            assert_eq!(said(&all), all);
        }
    }
}

//! Running an app's exporter (`docs/03-adapters-and-pipeline.md` §3.3): an
//! executable named by `[package.metadata.serge] export`, or the app's
//! library built for the host with `serge::exporter!`. The builder asks for
//! export v2 and still reads v1 from an app built against an older serge.

use std::path::{Path, PathBuf};
use std::process::Command;

use serge_web_ssr::export::{
    ExportRequest, ExportResult, LIBRARY_SYMBOL, OUTPUT_ENV, REQUEST_ENV, VERSION,
};

use crate::{BuildOptions, Error, Package, Workspace};

fn failed(e: impl std::fmt::Display) -> Error {
    Error::new(format!("building production bundle: {e}"))
}

/// The exit status [`run_library_exporter`] gives a library without
/// `serge::exporter!`.
pub const NO_EXPORTER: i32 = 3;

/// The hidden argument with which the builder runs its export host
/// (`hyve-serge`) to load a library exporter in a process of its own.
pub const EXPORT_HOST_ARG: &str = "__serge-export";

/// What exports the app's pages.
pub(crate) enum Exporter {
    /// An executable that runs `SergeApp::run()`.
    Binary(PathBuf),
    /// The app's library for the host, loaded by the export host.
    Library { dylib: PathBuf, host: PathBuf },
}

/// What the exporter answered.
pub(crate) enum Exported {
    /// v2: every page in one run.
    V2(ExportResult),
    /// v1: the route list; pages come from [`Exporter::v1_page`].
    V1(Vec<(String, bool)>),
}

/// The app's exporter, built: the `export` executable, else the library
/// when the build has an export host. `None` when there is none, or when
/// the library does not build for the host and nothing needs it
/// (`required`), as before export v2.
pub(crate) fn find(
    ws: &Workspace,
    package: &Package,
    opts: &BuildOptions,
    required: bool,
) -> Result<Option<Exporter>, Error> {
    if let Some(bin) = package.delivery.get("export") {
        let bin = bin
            .as_str()
            .filter(|b| package.bins.iter().any(|n| n == b))
            .ok_or_else(|| failed("metadata.serge.export must name an app binary"))?;
        let mut cmd = cargo(ws, package, opts);
        cmd.args(["--bin", bin]);
        if !cmd.status().map_err(failed)?.success() {
            return Err(failed("could not build page exporter"));
        }
        return Ok(Some(Exporter::Binary(
            profile_dir(ws, opts).join(format!("{bin}{}", std::env::consts::EXE_SUFFIX)),
        )));
    }
    let (Some(host), Some(lib), true) = (&opts.export_host, &package.lib_name, package.cdylib)
    else {
        return Ok(None);
    };
    // Building the library for this computer is only worth it for an app
    // that needs its pages exported or whose sources call
    // `serge::exporter!`. Any other web app (such as one made from a
    // template of serge 0.1.4) ships the shell at `/` as before, without
    // compiling its library, and maybe a native stack, for nothing.
    if !required && !calls_exporter(&package.dir) {
        return Ok(None);
    }
    let mut cmd = cargo(ws, package, opts);
    cmd.arg("--lib");
    if !cmd.status().map_err(failed)?.success() {
        if required {
            return Err(failed(format!(
                "`{}`'s library does not build for this computer, so its pages cannot be exported",
                package.name
            ))
            .hint("fix the build above, or name an executable with `[package.metadata.serge] export = \"<executable>\"`"));
        }
        eprintln!(
            "hyve-serge: `{}`'s library does not build for this computer; shipping the app shell at `/` only",
            package.name
        );
        return Ok(None);
    }
    let file = format!(
        "{}{lib}{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    Ok(Some(Exporter::Library {
        dylib: profile_dir(ws, opts).join(file),
        host: host.clone(),
    }))
}

/// Whether a Rust source in the package folder `dir` mentions
/// `exporter!`, wherever its library's sources are (`[lib] path`). Build
/// output (`target`) and folders whose names start with `.` are not read.
fn calls_exporter(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        match entry.file_type() {
            Ok(t) if t.is_dir() => {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name != "target" && !name.starts_with('.') && calls_exporter(&path)
            }
            Ok(t) if t.is_file() && path.extension().is_some_and(|e| e == "rs") => {
                std::fs::read_to_string(&path).is_ok_and(|s| s.contains("exporter!"))
            }
            _ => false,
        }
    })
}

fn cargo(ws: &Workspace, package: &Package, opts: &BuildOptions) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(&ws.root)
        .args(["build", "-p", &package.name]);
    if opts.release {
        cmd.arg("--release");
    }
    if !opts.features.is_empty() {
        cmd.arg("--features").arg(opts.features.join(","));
    }
    cmd
}

fn profile_dir(ws: &Workspace, opts: &BuildOptions) -> PathBuf {
    ws.target_dir
        .join(if opts.release { "release" } else { "debug" })
}

impl Exporter {
    /// Runs the exporter with `request`. `Ok(None)` when a library turns out
    /// to have no `serge::exporter!`.
    pub(crate) fn run(
        &self,
        package: &Package,
        request: &ExportRequest,
        work: &Path,
    ) -> Result<Option<Exported>, Error> {
        let request_file = tempfile::NamedTempFile::new_in(work).map_err(failed)?;
        std::fs::write(
            request_file.path(),
            serde_json::to_vec(request).map_err(failed)?,
        )
        .map_err(failed)?;
        let output = tempfile::NamedTempFile::new_in(work).map_err(failed)?;
        let mut cmd = match self {
            Exporter::Binary(binary) => {
                let mut cmd = Command::new(binary);
                cmd.env(REQUEST_ENV, request_file.path());
                cmd
            }
            Exporter::Library { dylib, host } => {
                let mut cmd = Command::new(host);
                cmd.arg(EXPORT_HOST_ARG)
                    .arg(dylib)
                    .arg(request_file.path())
                    .arg(output.path())
                    .env_remove(REQUEST_ENV);
                cmd
            }
        };
        cmd.current_dir(&package.dir)
            .env(OUTPUT_ENV, output.path())
            .env_remove("SERGE_EXPORT_PATH");
        let status = cmd.status().map_err(failed)?;
        if matches!(self, Exporter::Library { .. }) && status.code() == Some(NO_EXPORTER) {
            return Ok(None);
        }
        if !status.success() {
            return Err(failed("app page exporter failed"));
        }
        let content = std::fs::read_to_string(output.path()).map_err(failed)?;
        if content.trim_start().starts_with('[') {
            // An app on an older serge: export v1.
            let routes = serde_json::from_str(&content).map_err(failed)?;
            return Ok(Some(Exported::V1(routes)));
        }
        if content.is_empty() {
            return Err(failed("app did not export its routes"));
        }
        // The version first: another version may have another shape.
        let read = |e: serde_json::Error| failed(format!("the app's export result: {e}"));
        let answer: serde_json::Value = serde_json::from_str(&content).map_err(read)?;
        let version = answer.get("version").and_then(serde_json::Value::as_u64);
        let Some(version) = version else {
            return Err(failed("the app's export result has no version"));
        };
        if version != u64::from(VERSION) {
            return Err(failed(format!(
                "the app answered export v{version}; this builder reads v{VERSION} and v1"
            )));
        }
        let result: ExportResult = serde_json::from_value(answer).map_err(read)?;
        Ok(Some(Exported::V2(result)))
    }

    /// v1: one process per path, answering that path's `#serge-root` HTML.
    pub(crate) fn v1_page(
        &self,
        package: &Package,
        path: &str,
        work: &Path,
    ) -> Result<String, Error> {
        let Exporter::Binary(binary) = self else {
            return Err(failed("a library exporter speaks export v2 only"));
        };
        let file = tempfile::NamedTempFile::new_in(work).map_err(failed)?;
        let status = Command::new(binary)
            .current_dir(&package.dir)
            .env(OUTPUT_ENV, file.path())
            .env("SERGE_EXPORT_PATH", path)
            .env_remove(REQUEST_ENV)
            .status()
            .map_err(failed)?;
        if !status.success() {
            return Err(failed("app page exporter failed"));
        }
        std::fs::read_to_string(file.path()).map_err(failed)
    }
}

/// Loads the library exporter `dylib` (`serge::exporter!`) in this process
/// and has it answer the export request at `request` into `output`; the
/// export host (`hyve-serge`) calls this when run with
/// [`EXPORT_HOST_ARG`]. The status: 0 success, [`NO_EXPORTER`] when the
/// library has no exporter, other values failures (printed).
#[allow(unsafe_code)] // Loading the app's library and calling its C entry.
pub fn run_library_exporter(dylib: &Path, request: &Path, output: &Path) -> i32 {
    let (Some(request), Some(output)) = (path_c(request), path_c(output)) else {
        eprintln!("hyve-serge: export paths must be UTF-8 without NUL");
        return 1;
    };
    // SAFETY: the library is the app's own, built just now by `cargo
    // build --lib`; loading it runs no code of the app's but its
    // initializers, as running the app's executable would.
    let lib = match unsafe { libloading::Library::new(dylib) } {
        Ok(lib) => lib,
        Err(e) => {
            eprintln!("hyve-serge: loading {}: {e}", dylib.display());
            return 1;
        }
    };
    type Entry = unsafe extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char) -> i32;
    let symbol = format!("{LIBRARY_SYMBOL}\0");
    // SAFETY: `serge::exporter!` defines the symbol with this signature.
    let code = match unsafe { lib.get::<Entry>(symbol.as_bytes()) } {
        // SAFETY: two NUL-terminated strings that outlive the call.
        Ok(entry) => unsafe { entry(request.as_ptr(), output.as_ptr()) },
        Err(_) => NO_EXPORTER,
    };
    // Never unloaded: the library's thread-local destructors run at exit.
    std::mem::forget(lib);
    code
}

fn path_c(path: &Path) -> Option<std::ffi::CString> {
    std::ffi::CString::new(path.to_str()?).ok()
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;

    /// A package at `dir` for the exporter tests.
    pub(crate) fn package(dir: &Path) -> Package {
        Package {
            delivery: serde_json::Value::Null,
            name: "stub".into(),
            dir: dir.into(),
            lib_name: None,
            cdylib: false,
            web: true,
            desktop: None,
            bins: Vec::new(),
            features: Vec::new(),
        }
    }

    /// A shell script standing in for an app's exporter executable.
    pub(crate) fn stub(dir: &Path, body: &str) -> Exporter {
        let path = dir.join("exporter.sh");
        script(&path, &format!("set -e\n{body}"));
        Exporter::Binary(path)
    }

    /// Writes an executable shell script for a test to run.
    ///
    /// Another process writes it. Linux refuses to start a file that is open
    /// for writing anywhere ("Text file busy"), and a program that another
    /// test starts at that moment holds a copy of every file open here until
    /// it has started.
    pub(crate) fn script(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let status = Command::new("/bin/sh")
            .args(["-c", r#"printf '%s' "$1" > "$0" && chmod 755 "$0""#])
            .arg(path)
            .arg(format!("#!/bin/sh\n{body}\n"))
            .status()
            .unwrap();
        assert!(status.success(), "could not write {}", path.display());
    }

    pub(crate) fn request() -> ExportRequest {
        ExportRequest {
            version: VERSION,
            ssg: vec!["/".into()],
            ssr: Vec::new(),
            origin: None,
            assets_dir: None,
            trailing_slash: false,
        }
    }

    /// An app built against an older serge ignores the request and answers
    /// v1: its route list, then one process per path.
    pub(crate) const V1_APP: &str = r#"if [ -n "$SERGE_EXPORT_PATH" ]; then
  printf '<p>page %s</p>' "$SERGE_EXPORT_PATH" > "$SERGE_EXPORT_OUTPUT"
else
  printf '[["/",false],["/docs/{page}",false],["/admin",true]]' > "$SERGE_EXPORT_OUTPUT"
fi"#;

    #[test]
    fn only_an_app_that_calls_the_macro_has_its_library_built() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src/pages");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.path().join("src/lib.rs"), "pub fn app() {}\n").unwrap();
        for skipped in ["target/debug/build", ".git"] {
            let d = dir.path().join(skipped);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("out.rs"), "serge::exporter!(app);\n").unwrap();
        }
        assert!(!calls_exporter(dir.path()));
        std::fs::write(src.join("export.rs"), "serge::exporter!(crate::app);\n").unwrap();
        assert!(calls_exporter(dir.path()));
        assert!(!calls_exporter(&dir.path().join("missing")));
        // A library outside `src/` (`[lib] path = "web/lib.rs"`).
        let other = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(other.path().join("web")).unwrap();
        std::fs::write(other.path().join("web/lib.rs"), "serge::exporter!(app);\n").unwrap();
        assert!(calls_exporter(other.path()));
    }

    #[test]
    fn an_app_on_an_older_serge_is_read_as_export_v1() {
        let dir = tempfile::tempdir().unwrap();
        let exporter = stub(dir.path(), V1_APP);
        let package = package(dir.path());
        let Some(Exported::V1(routes)) = exporter.run(&package, &request(), dir.path()).unwrap()
        else {
            panic!("not read as v1");
        };
        assert_eq!(
            routes,
            [
                ("/".to_owned(), false),
                ("/docs/{page}".to_owned(), false),
                ("/admin".to_owned(), true)
            ]
        );
        assert_eq!(
            exporter.v1_page(&package, "/docs/a", dir.path()).unwrap(),
            "<p>page /docs/a</p>"
        );
    }

    #[test]
    fn the_request_reaches_a_binary_exporter() {
        let dir = tempfile::tempdir().unwrap();
        // Answers v2 only when the request names v2.
        let exporter = stub(
            dir.path(),
            r#"grep -q '"version":2' "$SERGE_EXPORT_REQUEST"
printf '{"version":2,"routes":[],"notFound":"static","pages":[],"assets":[]}' > "$SERGE_EXPORT_OUTPUT""#,
        );
        let answer = exporter
            .run(&package(dir.path()), &request(), dir.path())
            .unwrap();
        assert!(matches!(answer, Some(Exported::V2(r)) if r.routes.is_empty()));
    }

    #[test]
    fn an_answer_in_another_version_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let exporter = stub(
            dir.path(),
            r#"printf '{"version":3,"shape":"new"}' > "$SERGE_EXPORT_OUTPUT""#,
        );
        let Err(e) = exporter.run(&package(dir.path()), &request(), dir.path()) else {
            panic!("v3 accepted");
        };
        assert!(e.to_string().contains("export v3"), "{e}");
    }
}

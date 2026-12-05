//! The tools a web build needs besides Cargo: the Rust target
//! `wasm32-unknown-unknown` and the `wasm-bindgen` program of the version in
//! `Cargo.lock`.
//!
//! `hyve` tells a stage where it keeps tools for itself (`HYVE_TOOLS`) and,
//! when it runs `hyve dev` without `--no-install`, that a missing one may be
//! installed there (`HYVE_TOOLS_INSTALL=1`). Without them nothing is
//! installed and a missing tool is an error that says how to install it
//! (`docs/01-dx-and-dsl.md`, 없는 도구의 설치).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::Error;

pub(crate) const TARGET: &str = "wasm32-unknown-unknown";

/// Where tools are looked for and whether one may be installed.
pub(crate) struct Tools {
    /// The folder `hyve` keeps tools in, one folder per package and version.
    dir: Option<PathBuf>,
    /// Whether a missing tool may be installed.
    install: bool,
    /// The programs this runs, by the names `PATH` resolves.
    wasm_bindgen: PathBuf,
    cargo: PathBuf,
    rustc: PathBuf,
    rustup: PathBuf,
}

impl Tools {
    /// What the environment of this process says.
    pub(crate) fn from_env() -> Tools {
        let dir = std::env::var_os("HYVE_TOOLS")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute());
        let install =
            dir.is_some() && std::env::var_os("HYVE_TOOLS_INSTALL").is_some_and(|v| v == "1");
        Tools {
            dir,
            install,
            wasm_bindgen: "wasm-bindgen".into(),
            cargo: "cargo".into(),
            rustc: "rustc".into(),
            rustup: "rustup".into(),
        }
    }

    /// Adds the Rust target to the toolchain that `root` uses, if it may and
    /// the target is not there. When it cannot tell or cannot add it, the
    /// build that follows says what is missing.
    pub(crate) fn ensure_target(&self, root: &Path) -> Result<(), Error> {
        if !self.install {
            return Ok(());
        }
        let Ok(out) = Command::new(&self.rustc)
            .args(["--print", "target-libdir", "--target", TARGET])
            .current_dir(root)
            .output()
        else {
            return Ok(());
        };
        let libdir = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() || libdir.trim().is_empty() || Path::new(libdir.trim()).is_dir() {
            return Ok(());
        }
        eprintln!("hyve-serge: adding the Rust target {TARGET} (rustup target add {TARGET})");
        match Command::new(&self.rustup)
            .args(["target", "add", TARGET])
            .current_dir(root)
            .stdin(Stdio::null())
            .status()
        {
            Ok(status) if status.success() => Ok(()),
            Ok(_) => Err(
                Error::new(format!("could not add the Rust target `{TARGET}`")).hint(format!(
                    "`rustup target add {TARGET}` failed; its output is above"
                )),
            ),
            // Rust without rustup: nothing here can add a target.
            Err(_) => Ok(()),
        }
    }

    /// The `wasm-bindgen` to run for a workspace whose `Cargo.lock` has
    /// version `want`: the one on `PATH` if it is that version, then the one
    /// in `hyve`'s folder, then one installed there if that is allowed.
    pub(crate) fn wasm_bindgen(&self, want: Option<&str>) -> Result<PathBuf, Error> {
        let hint = format!(
            "cargo install wasm-bindgen-cli{}",
            want.map(|v| format!(" --version ={v}")).unwrap_or_default()
        );
        let fits = |said: &str| want.is_none_or(|w| said.split_whitespace().any(|t| t == w));
        let on_path = said_version(&self.wasm_bindgen);
        if on_path.as_deref().is_some_and(fits) {
            return Ok(self.wasm_bindgen.clone());
        }
        if let (Some(want), Some(dir)) = (want, &self.dir) {
            let root = dir.join(format!("wasm-bindgen-cli-{want}"));
            let program = root
                .join("bin")
                .join(format!("wasm-bindgen{}", std::env::consts::EXE_SUFFIX));
            if said_version(&program).as_deref().is_some_and(fits) {
                return Ok(program);
            }
            if self.install {
                if let Some(said) = &on_path {
                    eprintln!(
                        "hyve-serge: `wasm-bindgen` on PATH says {}, and this workspace uses wasm-bindgen {want}",
                        said.trim()
                    );
                }
                self.install_into(&root, dir, "wasm-bindgen-cli", want)?;
                return match said_version(&program) {
                    Some(said) if fits(&said) => Ok(program),
                    said => Err(Error::new(format!(
                        "`wasm-bindgen-cli` {want} was installed into {}, but `wasm-bindgen` there {}",
                        root.display(),
                        match said {
                            Some(said) => format!("says {}", said.trim()),
                            None => "could not be run".into(),
                        }
                    ))),
                };
            }
        }
        Err(match (on_path, want) {
            (Some(said), Some(want)) => Error::new(format!(
                "this workspace uses wasm-bindgen {want}, but `wasm-bindgen --version` says {}",
                said.trim()
            ))
            .hint(hint),
            _ => Error::new("`wasm-bindgen` is not installed").hint(hint),
        })
    }

    /// `cargo install <package> --version =<version> --locked --root <root>`,
    /// run in `dir` so that no workspace's configuration shapes a tool that
    /// others share, and built in a folder of its own there
    /// (`dir/.build/<package>-<version>`, removed once installed), as `hyve`
    /// installs its own tools. A page's stage gets
    /// `CARGO_TARGET_DIR=<target>/ui` from `hyve dev`, where the tool's
    /// release build would otherwise stay.
    fn install_into(
        &self,
        root: &Path,
        dir: &Path,
        package: &str,
        version: &str,
    ) -> Result<(), Error> {
        let failed = |why: String| {
            Error::new(format!("could not install `{package}` {version}: {why}"))
                .hint("`hyve dev --no-install` does not install anything")
        };
        std::fs::create_dir_all(dir).map_err(|e| failed(format!("{}: {e}", dir.display())))?;
        eprintln!(
            "hyve-serge: installing {package} {version} into {} (only hyve and its tools use it)",
            root.display()
        );
        // Cargo warns that the folder it installs into is not on `PATH`.
        // Here that is intended, so the install gets a `PATH` that has it.
        let rest = std::env::var_os("PATH").unwrap_or_default();
        let folders = std::iter::once(root.join("bin")).chain(std::env::split_paths(&rest));
        let path = std::env::join_paths(folders).unwrap_or(rest.clone());
        let build = dir.join(".build").join(format!("{package}-{version}"));
        let status = Command::new(&self.cargo)
            .args(["install", package, "--version"])
            .arg(format!("={version}"))
            .args(["--locked", "--root"])
            .arg(root)
            .current_dir(dir)
            .env("PATH", path)
            .env("CARGO_TARGET_DIR", &build)
            .stdin(Stdio::null())
            .status()
            .map_err(|e| failed(format!("could not run cargo: {e}")))?;
        if status.success() {
            let _ = std::fs::remove_dir_all(&build);
            Ok(())
        } else {
            Err(failed("`cargo install` failed; its output is above".into()))
        }
    }
}

/// What `<program> --version` prints, if the program can be run.
fn said_version(program: &Path) -> Option<String> {
    let out = Command::new(program).arg("--version").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp() -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "serge-web-dev-tools-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn script(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Stand-ins in `dir`: no `wasm-bindgen` on the path, a `cargo` whose
    /// `install` logs its arguments, writes the `CARGO_TARGET_DIR` it got to
    /// `dir/target-dir` (and builds there when that is inside `dir`) and
    /// leaves a `wasm-bindgen` that says `installs`, a `rustc` that names
    /// `dir/libdir` as the target's folder, and a `rustup` that logs and
    /// makes that folder.
    fn tools(dir: &Path, install: bool, installs: &str) -> Tools {
        let log = dir.join("log");
        script(
            &dir.join("cargo"),
            &format!(
                "echo \"cargo $*\" >> {log}\nprintf '%s' \"$CARGO_TARGET_DIR\" > \"{dir}/target-dir\"\ncase \"$CARGO_TARGET_DIR\" in \"{dir}\"/*) mkdir -p \"$CARGO_TARGET_DIR/release\" ;; esac\nmkdir -p \"$7/bin\"\nprintf '#!/bin/sh\\necho wasm-bindgen {installs}\\n' > \"$7/bin/wasm-bindgen\"\nchmod +x \"$7/bin/wasm-bindgen\"",
                log = log.display(),
                dir = dir.display()
            ),
        );
        script(
            &dir.join("rustc"),
            &format!("echo {}", dir.join("libdir").display()),
        );
        script(
            &dir.join("rustup"),
            &format!(
                "echo \"rustup $*\" >> {log}\nmkdir -p {libdir}",
                log = log.display(),
                libdir = dir.join("libdir").display()
            ),
        );
        Tools {
            dir: Some(dir.join("kept")),
            install,
            wasm_bindgen: dir.join("on-path").join("wasm-bindgen"),
            cargo: dir.join("cargo"),
            rustc: dir.join("rustc"),
            rustup: dir.join("rustup"),
        }
    }

    fn log(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("log")).unwrap_or_default()
    }

    #[test]
    fn a_missing_wasm_bindgen_is_installed_into_the_folder_when_allowed() {
        let dir = temp();
        let tools = tools(&dir, true, "0.2.130");
        let kept = dir.join("kept/wasm-bindgen-cli-0.2.130");

        let program = tools.wasm_bindgen(Some("0.2.130")).unwrap();
        assert_eq!(program, kept.join("bin/wasm-bindgen"));
        assert_eq!(
            log(&dir),
            format!(
                "cargo install wasm-bindgen-cli --version =0.2.130 --locked --root {}\n",
                kept.display()
            )
        );

        // The next build finds it there, also when it may not install.
        std::fs::remove_file(dir.join("log")).unwrap();
        for install in [true, false] {
            let tools = Tools {
                install,
                ..tools_like(&tools)
            };
            assert_eq!(tools.wasm_bindgen(Some("0.2.130")).unwrap(), program);
        }
        assert_eq!(log(&dir), "");
    }

    /// The install builds in a folder of its own beside the installed tools,
    /// not in the `CARGO_TARGET_DIR` this process has (a page's stage has
    /// `<target>/ui`), and removes that folder once installed.
    #[test]
    fn an_install_builds_in_a_folder_of_its_own_and_removes_it() {
        let dir = temp();
        let tools = tools(&dir, true, "0.2.130");
        tools.wasm_bindgen(Some("0.2.130")).unwrap();

        let build = dir.join("kept/.build/wasm-bindgen-cli-0.2.130");
        assert_eq!(
            std::fs::read_to_string(dir.join("target-dir")).unwrap(),
            build.display().to_string()
        );
        // The stand-in built there (`.build` is left from that), and the
        // build folder itself is gone.
        assert!(dir.join("kept/.build").is_dir());
        assert!(!build.exists());
    }

    fn tools_like(tools: &Tools) -> Tools {
        Tools {
            dir: tools.dir.clone(),
            install: tools.install,
            wasm_bindgen: tools.wasm_bindgen.clone(),
            cargo: tools.cargo.clone(),
            rustc: tools.rustc.clone(),
            rustup: tools.rustup.clone(),
        }
    }

    #[test]
    fn nothing_is_installed_without_leave() {
        let dir = temp();
        let no_leave = tools(&dir, false, "0.2.130");
        let error = no_leave.wasm_bindgen(Some("0.2.130")).unwrap_err();
        assert_eq!(error.message, "`wasm-bindgen` is not installed");
        assert_eq!(
            error.hint.as_deref(),
            Some("cargo install wasm-bindgen-cli --version =0.2.130")
        );
        no_leave.ensure_target(&dir).unwrap();

        // Leave without a folder is no leave.
        let no_folder = Tools {
            dir: None,
            ..tools(&dir, true, "0.2.130")
        };
        assert!(no_folder.wasm_bindgen(Some("0.2.130")).is_err());
        assert_eq!(log(&dir), "");
        assert!(!dir.join("kept").exists());
    }

    #[test]
    fn a_wasm_bindgen_on_the_path_is_used_or_left_alone() {
        let dir = temp();
        let tools = tools(&dir, true, "0.2.130");
        let on_path = dir.join("on-path/wasm-bindgen");

        script(&on_path, "echo wasm-bindgen 0.2.130");
        assert_eq!(tools.wasm_bindgen(Some("0.2.130")).unwrap(), on_path);
        assert_eq!(log(&dir), "");

        script(&on_path, "echo wasm-bindgen 0.2.99");
        let before = std::fs::read(&on_path).unwrap();
        let program = tools.wasm_bindgen(Some("0.2.130")).unwrap();
        assert_eq!(
            program,
            dir.join("kept/wasm-bindgen-cli-0.2.130/bin/wasm-bindgen")
        );
        assert_eq!(std::fs::read(&on_path).unwrap(), before);

        // Without leave, another version is the error it was.
        let dir = temp();
        let tools = super::tests::tools(&dir, false, "0.2.130");
        script(
            &dir.join("on-path/wasm-bindgen"),
            "echo wasm-bindgen 0.2.99",
        );
        assert_eq!(
            tools.wasm_bindgen(Some("0.2.130")).unwrap_err().message,
            "this workspace uses wasm-bindgen 0.2.130, but `wasm-bindgen --version` says wasm-bindgen 0.2.99"
        );
    }

    #[test]
    fn an_install_that_gives_another_version_is_an_error_with_the_folder() {
        let dir = temp();
        let tools = tools(&dir, true, "0.2.1");
        let error = tools.wasm_bindgen(Some("0.2.130")).unwrap_err();
        assert_eq!(
            error.message,
            format!(
                "`wasm-bindgen-cli` 0.2.130 was installed into {}, but `wasm-bindgen` there says wasm-bindgen 0.2.1",
                dir.join("kept/wasm-bindgen-cli-0.2.130").display()
            )
        );
    }

    #[test]
    fn the_target_is_added_once_when_allowed() {
        let dir = temp();
        let tools = tools(&dir, true, "0.2.130");
        tools.ensure_target(&dir).unwrap();
        assert_eq!(log(&dir), format!("rustup target add {TARGET}\n"));
        tools.ensure_target(&dir).unwrap();
        assert_eq!(log(&dir), format!("rustup target add {TARGET}\n"));

        // Rust without rustup is not an error here.
        let dir = temp();
        let no_rustup = Tools {
            rustup: dir.join("no-such-program"),
            ..super::tests::tools(&dir, true, "0.2.130")
        };
        no_rustup.ensure_target(&dir).unwrap();
    }
}

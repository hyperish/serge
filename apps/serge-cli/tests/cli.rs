//! `hyve-serge`: the stage protocol, usage errors, and a real web build of
//! the playground.
#![allow(missing_docs)]

use std::process::Command;

fn hyve_serge(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap()
}

#[test]
fn stages_answer_hyve() {
    let out = hyve_serge(&["stages"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(
        lines,
        [env!("CARGO_PKG_VERSION"), "build", "widgets", "dev"]
    );
    for flag in ["--version", "-V"] {
        let out = hyve_serge(&[flag]);
        assert!(out.status.success(), "{flag}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            format!("hyve-serge {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
    for flag in ["--help", "-h"] {
        let out = hyve_serge(&[flag]);
        assert!(out.status.success(), "{flag}");
        assert!(String::from_utf8_lossy(&out.stdout).starts_with("usage:"));
    }
}

#[test]
fn usage_errors_exit_2() {
    for args in [
        &[][..],
        &["deploy"],
        &["--version", "x"],
        &["build", "--port", "1"],
        &["dev", "--web", "--native"],
    ] {
        let out = hyve_serge(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("usage:"),
            "{args:?}"
        );
    }
    let out = hyve_serge(&["build", "-p", "no-such-package"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no package `no-such-package`"));
}

#[test]
fn builds_the_playground_for_the_browser() {
    let out_dir = std::env::temp_dir().join(format!("serge-cli-bundle-{}", std::process::id()));
    let out = hyve_serge(&[
        "build",
        "--debug",
        "-p",
        "serge-playground",
        "--out",
        out_dir.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for f in ["index.html", "app.js", "app_bg.wasm"] {
        assert!(out_dir.join(f).is_file(), "{f} missing");
    }
    let wasm = std::fs::read(out_dir.join("app_bg.wasm")).unwrap();
    assert_eq!(&wasm[..4], b"\0asm");
    let html = std::fs::read_to_string(out_dir.join("index.html")).unwrap();
    assert!(html.contains("serge-root") && html.contains("/assets/"));
    let checked = serge_web_ssr::VerifiedBundle::open(&out_dir, &["/v1"]).unwrap();
    assert!(
        checked
            .manifest
            .routes
            .iter()
            .any(|r| r.pattern() == "/projects")
    );
    assert!(html.contains("data-serge-prerendered"));
    // The app's serge.css is a hashed asset every page links in its head,
    // so a page has its theme and widget styles without scripts.
    let css = checked
        .manifest
        .assets
        .iter()
        .find(|a| a.url.ends_with("/serge.css"))
        .expect("serge.css asset");
    let link = format!(
        r#"<link rel="stylesheet" id="serge-style" href="{}">"#,
        css.url
    );
    let head = &html[..html.find("</head>").expect("head")];
    assert!(head.contains(&link), "{html}");
    assert!(head.contains(r#"<meta name="color-scheme" content="light dark">"#));
    let sheet = String::from_utf8(checked.assets[&css.url].to_vec()).unwrap();
    assert!(sheet.starts_with("/* serge.css"), "{sheet}");
    assert!(sheet.contains("@media (prefers-color-scheme: dark)"));
    assert!(sheet.contains(".serge-card {"));
    // Server HTML carries no theme's resolved colors.
    let root = &html[html.find("data-serge-prerendered").unwrap()..];
    assert!(root.contains("var(--serge-muted)"), "{root}");

    // No `/favicon.ico` request (a 404 in the console) unless the app adds one.
    assert!(
        html.contains(r#"<link rel="icon" href="data:,">"#),
        "{html}"
    );
    // A client build: no server bodies or database code in the module.
    let text = String::from_utf8_lossy(&wasm);
    assert!(
        !text.contains("INSERT INTO projects"),
        "the server-only project insert leaked into the web build"
    );
    let _ = std::fs::remove_dir_all(out_dir);
}

/// Under `hyve dev` (`HYVE_STAGE_LIFELINE=stdin`) the development session stops when
/// its stdin closes, and its port is free again.
#[test]
fn dev_stops_when_hyve_closes_its_stdin() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let port = 18_000 + (std::process::id() % 1_000) as u16 * 20;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(["dev", "--web", "--no-watch", "-p", "serge-playground"])
        .args(["--port", &port.to_string()])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HYVE_STAGE_LIFELINE", "stdin")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Read stderr until the tool exits (a closed pipe would fail its
    // later prints); the served address comes over a channel.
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
    let addr = match rx.recv_timeout(Duration::from_secs(600)) {
        Ok(addr) => addr,
        Err(_) => {
            let _ = child.kill();
            panic!("never served:\n{}", reader.join().unwrap());
        }
    };
    assert!(std::net::TcpStream::connect(&addr).is_ok());

    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        assert!(
            Instant::now() < deadline,
            "the development session did not stop"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    let said = reader.join().unwrap();
    assert!(status.success(), "{status}\n{said}");
    assert!(
        std::net::TcpStream::connect(&addr).is_err(),
        "{addr} still served"
    );
}

/// `dev` is offered only where there is an app to run.
#[test]
fn dev_is_offered_only_with_an_app() {
    let dir = std::env::temp_dir().join(format!("serge-cli-noapp-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"lib-only\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .arg("stages")
        .current_dir(&dir)
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        [env!("CARGO_PKG_VERSION"), "build", "widgets"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A one-package workspace whose `[package.metadata.serge]` is `metadata`.
fn app_with(tag: &str, metadata: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("serge-cli-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{tag}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[package.metadata.serge]\n{metadata}\n\n[workspace]\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "").unwrap();
    dir
}

fn stages_in(dir: &std::path::Path) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .arg("stages")
        .current_dir(dir)
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .skip(1)
        .map(str::to_owned)
        .collect()
}

/// `docs/01-dx-and-dsl.md`, "옵션 없는 `dev`가 띄우는 것": an app is a
/// package with the page or the desktop window, and `dev` is offered for
/// either. A phone-only app has nothing to run here.
#[test]
fn a_desktop_only_app_is_an_app_and_a_phone_only_one_is_not() {
    let desktop = app_with("desk-only", "web = false\ndesktop = true");
    assert_eq!(stages_in(&desktop), ["build", "widgets", "dev"]);
    let phone = app_with("phone-only", "web = false\ndesktop = false");
    assert_eq!(stages_in(&phone), ["build", "widgets"]);

    // Named with `-p`, it says there is nothing to run and how to build it.
    let out = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(["dev", "-p", "phone-only"])
        .current_dir(&phone)
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("has nothing to run here") && said.contains("hyve build --format"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(desktop);
    let _ = std::fs::remove_dir_all(phone);
}

/// `--native` on an app that says it has no window does not take whatever
/// binary the package has for one: it says the app has no window.
#[test]
fn native_is_refused_by_an_app_without_a_window() {
    let dir = app_with("no-window", "web = true\ndesktop = false");
    // The only binary is not the app: a full-stack app's is its server.
    std::fs::create_dir_all(dir.join("src/bin")).unwrap();
    std::fs::write(dir.join("src/bin/server.rs"), "fn main() {}\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hyve-serge"))
        .args(["dev", "--native"])
        .current_dir(&dir)
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("has no desktop window") && said.contains("desktop = true"),
        "{said}"
    );
    assert!(!dir.join("target").exists(), "nothing was built");
    let _ = std::fs::remove_dir_all(dir);
}

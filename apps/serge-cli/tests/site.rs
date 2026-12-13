//! The site fixture (`apps/serge-site`) through `hyve-serge`: `public/`
//! files at their own addresses in the dev server and the production
//! bundle (`docs/03-adapters-and-pipeline.md` §3.5).
#![allow(missing_docs)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const SECURITY_TXT: &str = include_str!("../../serge-site/public/.well-known/security.txt");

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

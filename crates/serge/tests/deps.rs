//! The dependency boundary (`docs/02-architecture.md` §2): the web build
//! links no native stack, the native build no browser bindings, a client
//! build of an app links no server runtime, and a web-only app's library
//! for the host (its page exporter) no window or GPU stack.
#![cfg(not(target_arch = "wasm32"))]
#![allow(missing_docs)]

use std::collections::BTreeSet;
use std::process::Command;

fn tree(package: &str, target: Option<&str>) -> BTreeSet<String> {
    tree_with(package, target, &[])
}

fn tree_with(package: &str, target: Option<&str>, args: &[&str]) -> BTreeSet<String> {
    let mut cmd = Command::new(env!("CARGO"));
    cmd.args([
        "tree", "-q", "-p", package, "-e", "normal", "--prefix", "none",
    ])
    .args(args)
    .current_dir(env!("CARGO_MANIFEST_DIR"));
    if let Some(t) = target {
        cmd.args(["--target", t]);
    }
    let out = cmd.output().expect("cargo tree");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
        .collect()
}

fn none_of(set: &BTreeSet<String>, banned: &[&str], what: &str) {
    let found: Vec<_> = banned.iter().filter(|b| set.contains(**b)).collect();
    assert!(found.is_empty(), "{what} links {found:?}");
}

#[test]
fn targets_link_only_their_stack() {
    let web = tree("serge", Some("wasm32-unknown-unknown"));
    assert!(web.contains("serge-web-dom"));
    none_of(
        &web,
        &[
            "taffy",
            "parley",
            "vello_cpu",
            "winit",
            "softbuffer",
            "wgpu",
            "tokio",
            "hyper",
            "rustls",
            "ring",
            "serge-native",
            "serge-platform-desktop",
        ],
        "the web build",
    );
    let native = tree("serge", None);
    assert!(native.contains("serge-native") && native.contains("winit"));
    none_of(
        &native,
        &["serge-web-dom", "web-sys", "wasm-bindgen", "js-sys"],
        "the native build",
    );
    let client = tree("serge-playground", Some("wasm32-unknown-unknown"));
    none_of(
        &client,
        &["orbic", "orbic-core", "orbic-db", "tokio"],
        "the playground's web build",
    );
}

/// An app's pages are compiled by its build script: neither its wasm nor
/// its program has the compiler.
#[test]
fn the_markdown_compiler_is_in_no_program() {
    let compiler = &["serge-content", "pulldown-cmark", "syntect"];
    for package in ["serge", "serge-site", "serge-playground"] {
        for target in [None, Some("wasm32-unknown-unknown")] {
            none_of(&tree(package, target), compiler, package);
        }
    }
}

/// The window, renderers and layout stacks of the `native` feature.
const NATIVE_STACK: &[&str] = &[
    "taffy",
    "parley",
    "vello_cpu",
    "winit",
    "softbuffer",
    "wgpu",
    "serge-native",
    "serge-native-cpu",
    "serge-native-gpu",
    "serge-platform-desktop",
];

/// Without `native` (`default-features = false`) serge builds for the host
/// to export pages only; a web-only app such as the site fixture does so.
#[test]
fn the_host_build_without_native_links_no_window_or_gpu() {
    let bare = tree_with("serge", None, &["--no-default-features"]);
    assert!(bare.contains("serge-web-ssr"));
    none_of(&bare, NATIVE_STACK, "serge without `native`");
    none_of(
        &tree("serge-site", None),
        NATIVE_STACK,
        "the site fixture's exporter",
    );
}

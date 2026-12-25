# Changelog

All notable changes to serge are recorded in this file: the crates published
from this repository and the `hyve-serge` command (`serge-cli`). The format
follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), newest
first. Dates are the crates.io publication dates (UTC).

The Hyperish family (hyve, orbic and serge) is a 0.x preview. Releases so far
have shipped breaking changes in patch versions, so a patch bump does not mean
a compatible upgrade. hyve, orbic and serge are released together at the same
version and pin each other exactly (for example `=0.1.4`), so upgrade all three
together. Entries that break existing users start with **Breaking:**.

## [Unreleased]

### Added

- This changelog, and a security policy in `SECURITY.md`.
- Widgets for pages of text: `Heading`, `Paragraph`, `Strong`, `Em`, `Code`,
  `Span`, `CodeBlock`, `List` and `ListItem`, `Image`, `Table` with
  `TableHead`, `TableBody`, `TableRow` and `TableCell`, `Disclosure`, and
  `SkipLink`. On the web they are the matching HTML elements, the same bytes
  from the server and the browser. Native windows draw them simply: a
  paragraph in one style, tables with equal columns, and an image as a box
  with its description.
- `role` and `label` on every widget, for landmarks and screen-reader names on
  the web and through AccessKit on native; `line_height` on every widget;
  `variant` on `Text` and `Paragraph`. `Link` takes inline widgets.
- `web_asset!("img/hero.png")`: a file of the app's `web/` folder by its
  hashed production address, with an image's size read at compile time. The
  dev server resolves the same address, and a production build fails when a
  page or the program names an asset the bundle does not have.
- `serge-content`, a new crate for an app's `build.rs`: it compiles the
  Markdown files of `content/`, with TOML front matter, into typed static
  data (`serge::content!()`, `serge::content::Page`) with a table of
  contents, anchors, links between files, images by hash and size, and
  highlighted code. A build with a wrong page stops and shows every problem
  with its line. Nothing of the crate is in the app's program or its wasm.
- `Prose { doc: page.body }` draws such a document with the content widgets,
  the same bytes from the server and the browser. A native window shows a box
  with the document's title for now.
- `web::data_*` sets a `data-*` attribute, and the classes `serge-no-script`
  and `serge-script-only` show a widget only without or only with JavaScript.
- `hyve dev` and `hyve-serge dev --web` show `static` pages, which the
  browser does not draw: for an app that has them, a development build runs
  the app's exporter too, and the dev server answers with its HTML. Saving a
  Markdown page reloads it, unknown addresses get the app's 404 page, and a
  build or an export that fails leaves the last good one. Apps without
  `static` routes build as before.
- A static export checks every `href` and `src` of its pages: each leads to a
  file of the site, with its anchor, or to another host.
  `site = { link_hosts = [".."] }` lists the hosts pages may link to.
- `site = { search = true }` indexes a static export with
  [Pagefind](https://pagefind.app) 1.6.0, which has to be installed
  (`cargo install pagefind --version =1.6.0 --locked`).
- `serge-asset`, a new crate with the file reader `web_asset!` had, which
  `serge-content` uses too.

### Changed

- **Breaking:** `Kind`, `Node`, `Attr`, `AttrValue` and `StyleProp` have new
  variants, `Kind::ALL` is longer, `Kind::html` is gone (use `Kind::shape`),
  and `Widget::resolve_style`, `serge_native_text`'s `layout`, `layout_ref`
  and `measure` take one more argument.
- **Breaking:** in `serge-web-dev`, `DevServer::development` and
  `DevServer::replace` take a `DevBuild`, which `build_dev` makes, instead of
  a folder.
- Hidden files in `web/` (`.gitignore`, `.DS_Store`) are no longer copied
  into the bundle.
- In `ui!` text without arguments, `{{` and `}}` are the braces `{` and `}`,
  as they already were in text with arguments.
- Quotes in server-rendered text are written as they are instead of as
  `&quot;`, as the browser writes them.
- README: a status note says serge is a 0.x preview whose patch releases
  have shipped breaking changes, released together with hyve and orbic. The
  120 fps figure, which was never measured, is removed. The SSR wording for
  the web target is narrowed to what ships: `ssg` routes are prerendered at
  build time, and routes listed in `ssr` are rendered per request by orbic
  through the app's `SergeSsrHandler`.
- CI only: the iOS simulator job ("iOS system UI, WidgetKit and Shortcuts")
  waits until iOS has indexed the freshly installed app before it drives the
  Shortcuts search and the widget screens. It reruns a scenario once, and only
  when the screen visibly does not list the app.
  ([#25](https://github.com/hyperish/serge/pull/25))

### Fixed

- The production web build (`serge-web-dev`) writes its files (hashed
  assets, pages, `index.html`, `serge-bundle.json`) with mode 0644, narrowed
  by the process umask. Through 0.1.4 they kept the temporary file's 0600
  after the rename, so a static server running as another user could not
  read them.
  ([#27](https://github.com/hyperish/serge/pull/27))

## [0.1.5] - 2026-12-24

Released together with hyve 0.1.5 and orbic 0.1.5, as a hotfix on 0.1.4 from
its own branch: nothing under Unreleased is in it.

### Fixed

- A project without a `Cargo.lock` resolves serge again. serge now requires
  `serde = "=1.0.230"`; 0.1.4 requires `=1.0.229`, which crates.io has yanked.

## [0.1.4] - 2026-12-06

### Added

- Prebuilt `hyve-serge` archives on the `v0.1.4` GitHub release for five
  targets: aarch64-apple-darwin, x86_64-apple-darwin,
  x86_64-unknown-linux-musl, aarch64-unknown-linux-musl and
  x86_64-pc-windows-msvc. `SHA256SUMS` is signed by the hyperish release key
  (Ed25519) in `SHA256SUMS.sig`. `hyve dev` 0.1.4 downloads them instead of
  compiling `serge-cli`; if they are not there, it says so once and compiles.
  ([#21](https://github.com/hyperish/serge/pull/21),
  [#23](https://github.com/hyperish/serge/pull/23),
  [#26](https://github.com/hyperish/serge/pull/26))

### Fixed

- When `hyve-serge` has to compile `wasm-bindgen-cli`, it builds it in a
  folder of its own, `hyve-tools/.build/wasm-bindgen-cli-<version>` in the
  Cargo home, and removes that folder once the install succeeds. Under
  `hyve dev` 0.1.4, which builds a page in `target/ui`, serge-cli 0.1.3 would
  leave that release build in the project's `target/ui/release`.
  ([#22](https://github.com/hyperish/serge/pull/22))

## [0.1.3] - 2026-12-05

### Added

- A `desktop` key in `[package.metadata.serge]`, beside `web`. A bare `dev`
  starts the page when `web = true` and the window when `desktop = true`; with
  `desktop = false` the window is not built. An app without the key
  (templates up to 0.1.2) behaves as before: the window next to the page. A
  package with `desktop = true` and no page is an app too: `dev` is offered
  for it and `--native` finds it.
  ([#16](https://github.com/hyperish/serge/pull/16))

### Changed

- The workspace `Cargo.lock` moves off the yanked `pin-project-lite` 0.2.18.
  ([#20](https://github.com/hyperish/serge/pull/20))

### Fixed

- `--native` on an app with `desktop = false` builds nothing and says the app
  has no desktop window, with a hint. Before, it took the package's only
  binary (for a web-only full-stack app, its server) for the window and failed
  with a Cargo error. ([#17](https://github.com/hyperish/serge/pull/17))
- An Android widget `Icon` whose name cannot be a drawable resource name
  (lowercase a-z, 0-9 and `_`, a letter first, not a Java keyword) is a
  compile error at the string literal. Before, the check ran only at
  `hyve build`, its error pointed at the widget's function rather than the
  string, and Java keywords passed it. Generated Kotlin wraps the name in
  backticks, so `in` and `object` compile.
  ([#19](https://github.com/hyperish/serge/pull/19))
- Every published crate carries the MIT `LICENSE` file. Up to 0.1.2,
  `serge-cli` and most other packages had none.
  ([#20](https://github.com/hyperish/serge/pull/20))

### Security

- **Breaking:** `Link` gives `<a href>` only values without a scheme and
  `http`, `https`, `mailto` and `tel` URLs. Any other scheme (for example
  `javascript:` or `data:`) renders without an `href`, and the DOM removes an
  earlier one. Before, `to` reached the `href` unchecked, and a click on
  server-rendered HTML before the wasm mounted followed a `javascript:` href
  in the app's origin. Server rendering and the DOM use the same check,
  `serge_core::link_href`. ([#18](https://github.com/hyperish/serge/pull/18))

## [0.1.2] - 2026-12-01

### Added

- The web build installs the tools it lacks when `hyve dev` allows it
  (hyve 0.1.2): the Rust target `wasm32-unknown-unknown`, added with
  `rustup target add`, and `wasm-bindgen-cli` at the version in the
  workspace's `Cargo.lock`, installed into `hyve-tools` in the Cargo home, not
  onto `PATH`. A `wasm-bindgen` on `PATH` is used if its version matches and
  is otherwise left as it is. Without `rustup` the target is not added and the
  build says what is missing. `hyve-serge` run directly, `hyve build` and
  `hyve dev --no-install` install nothing and say how to install, as before.
  ([#14](https://github.com/hyperish/serge/pull/14))

### Changed

- serge depends on hyve without its command (`default-features = false`), so
  building serge does not compile the `hyve` CLI now that the `hyve` package
  carries it behind a default `cli` feature.
  ([#12](https://github.com/hyperish/serge/pull/12))

## [0.1.1] - 2026-11-30

### Changed

- Native rendering reuses the previous layout for scrolling and other
  paint-only frames. Tree edits, reactive changes and viewport changes,
  including canvas resize callbacks, still run layout again.
  ([#4](https://github.com/hyperish/serge/pull/4))

### Fixed

- Hotpatch: if the app's inputs cannot be read back after a native rebuild,
  the CLI says so and retries once. Before, it silently left the old window
  running. ([#5](https://github.com/hyperish/serge/pull/5))
- Widgets: old `target/serge-widgets/*/generation-*` trees are removed once
  idle for ten minutes. The current and previous generations are kept.
  ([#5](https://github.com/hyperish/serge/pull/5))
- **Breaking:** production web build: in scripts and HTML, a bare relative
  asset path is rewritten only where a URL goes, so a string like
  `a.download = "logo.png"` or `name == "logo.png"` stays as written. A URL
  position is after a URL attribute or property (`src`, `href`, `poster`,
  `action`, `formaction`, `data-*src`) and `=`, or the first argument of
  `new URL`, `fetch`, `Worker`, `SharedWorker`, `import()`, `importScripts`,
  `Audio`, `EventSource`, `serviceWorker.register` or `url()`. `./` and `/`
  paths, CSS and manifests are rewritten as before. A bare path passed to your
  own function (`loadImage("logo.png")`) is no longer rewritten; write
  `./logo.png` instead. ([#5](https://github.com/hyperish/serge/pull/5))

## [0.1.0] - 2026-11-27

The first release without a prerelease suffix.

### Added

- iOS and Android targets, drawn by the native renderer without a WebView.
  `serge::android::launch` starts an app from an Android NativeActivity, and
  `serge::ios::run_windows` opens its windows on iOS. On Android, controls are
  laid out inside the system bars, the camera cutout and the keyboard.
  ([#2](https://github.com/hyperish/serge/pull/2))
- Platform services behind the `native-system` feature, in `serge::sys` and
  `serge::hw`: clipboard, file panels and dialogs on the desktop; a credential
  store; notifications and haptics on iOS, Android and macOS; sensors and
  stylus input on iOS and Android; the camera (`native-camera` on Apple
  platforms) and the microphone; Secure Enclave keys and biometrics on Apple
  platforms. Bluetooth LE (`bluetooth`) and MIDI (`midi`) have features of
  their own, and `desktop-system` adds menus, status items, global hotkeys and
  task progress on the desktop.
  ([#2](https://github.com/hyperish/serge/pull/2))
- iOS and Android widgets. `#[serge::ios::widget]` generates a WidgetKit
  timeline widget and its App Intent, `#[serge::ios::live_activity]` a Live
  Activity, `#[serge::android::widget]` a Jetpack Glance widget and
  `#[serge::android::ongoing_notification]` an ongoing system notification.
  `hyve-serge build` writes their Swift and Kotlin sources for the files an
  app lists in `[package.metadata.serge] widgets`, and
  `hyve-serge widgets -p <package>` writes only those sources.
  ([#2](https://github.com/hyperish/serge/pull/2),
  [d97433b](https://github.com/hyperish/serge/commit/d97433b))
- The production web build. `hyve-serge build` writes content-hashed assets,
  the build's pages and a `serge-bundle.json` manifest, and replaces the
  manifest only once the new build is verified. Public routes listed in `ssg`
  are prerendered to HTML at build time and adopted by the browser; listing a
  protected route there fails the build. Routes listed in `ssr` are rendered
  per request by orbic through the app's `SergeSsrHandler` (`serge-web-ssr`).
  Both lists need the binary named in `export`.
  ([#2](https://github.com/hyperish/serge/pull/2))
- `hyve-serge dev --native` rebuilds the app and restarts its window when a
  source changes, and values held in `serge::dev_signal` survive the restart.
  On macOS arm64, with `native_hotpatch = true` under `[serge]` in
  `hyve.toml` and dx 0.7.10 installed, it patches changed render code into
  the running window instead. ([#2](https://github.com/hyperish/serge/pull/2))
- Opt-in features: `webview` (local WebView slots with a validated state and
  event bridge), `ionic` (adaptive web navigation, focus-managed sheets and
  touch interactions) and `realtime` (authenticated room streams on desktop
  and web). ([#2](https://github.com/hyperish/serge/pull/2))
- Six crates: `serge-adapter-webview`, `serge-native-hotpatch`,
  `serge-native-sys`, `serge-web-ionic`, `serge-web-ssr` and
  `serge-widget-codegen`. With `serge-cli`, 21 packages are published.

### Changed

- **Breaking:** `hyve-serge preview` is renamed `hyve-serge dev`.
  ([d97433b](https://github.com/hyperish/serge/commit/d97433b))

## [0.1.0-alpha.1] - 2026-11-25

This entry covers the prereleases 0.1.0-alpha.0 (the first 0.1.0 prerelease,
15 packages on crates.io) and 0.1.0-alpha.1, both published on 2026-11-25.

### Added

- serge core, `ui!` and `#[component]`, the native runtime, the CPU renderer,
  the desktop window and the router.
  ([51a6722](https://github.com/hyperish/serge/commit/51a6722))
- The web DOM target, the remote transport, the ring buffer and the
  playground app. ([32f4d60](https://github.com/hyperish/serge/commit/32f4d60))
- `hyve-serge`: web bundles, a dev server and previews
  ([d6e2622](https://github.com/hyperish/serge/commit/d6e2622)). `hyve preview`
  runs the page and the orbic backend together
  ([99d1527](https://github.com/hyperish/serge/commit/99d1527)).
- Readable compile errors for `ui!` misuse, with compile-fail tests.
  ([fe382dc](https://github.com/hyperish/serge/commit/fe382dc))
- A wgpu renderer with one draw call per frame, checked against the CPU
  renderer. ([d20afee](https://github.com/hyperish/serge/commit/d20afee))
- On the web, widgets are cloned from one template per place in the source.
  ([79a75df](https://github.com/hyperish/serge/commit/79a75df))
- `SharedRingBuf` on hyve's lock-free ring.
  ([da6cd7d](https://github.com/hyperish/serge/commit/da6cd7d))
- `https://` for the native remote transport.
  ([0ed448a](https://github.com/hyperish/serge/commit/0ed448a))
- 0.1.0-alpha.1: `hyve-serge --version`
  ([c3115ea](https://github.com/hyperish/serge/commit/c3115ea)), and the
  default page asks for no favicon
  ([0f1d7a1](https://github.com/hyperish/serge/commit/0f1d7a1)).

### Changed

- The license is MIT only. 0.0.1-alpha.0 was published as
  `MIT OR Apache-2.0`.
  ([a192977](https://github.com/hyperish/serge/commit/a192977))

## [0.0.1-alpha.0] - 2026-11-19

### Added

- The `serge` crate as a scaffold: a placeholder with target-neutral style,
  element and render-target types, published under `MIT OR Apache-2.0`.
  ([5930afc](https://github.com/hyperish/serge/commit/5930afc))

[Unreleased]: https://github.com/hyperish/serge/compare/v0.1.5...HEAD
[0.1.5]: https://github.com/hyperish/serge/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/hyperish/serge/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/hyperish/serge/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/hyperish/serge/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/hyperish/serge/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/hyperish/serge/compare/v0.1.0-alpha.1...v0.1.0
[0.1.0-alpha.1]: https://github.com/hyperish/serge/compare/v0.0.1-alpha.0...v0.1.0-alpha.1
[0.0.1-alpha.0]: https://github.com/hyperish/serge/tree/v0.0.1-alpha.0

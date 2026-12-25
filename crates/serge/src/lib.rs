//! `serge` — the Hyperish family's UI framework: one `ui!` markup for the
//! web (real DOM) and native targets (GPU/CPU rendering, no WebView).
//!
//! ```ignore
//! use hyve::prelude::*;
//! use serge::prelude::*;
//!
//! #[component]
//! pub fn CounterCard() -> Element {
//!     let mut count = signal(0);
//!     ui! {
//!         Card { padding: 16px, gap: 12px,
//!             Text { "Count: {count()}" }
//!             Button { text: "Increment", clicked => { count += 1; } }
//!         }
//!     }
//! }
//! ```

/// `#[derive(Pod, Zeroable)]` for [`SharedRingBuf`] samples, with
/// `#[bytemuck(crate = "serge::bytemuck")]`.
pub use hyve::bytemuck;
#[cfg(feature = "realtime")]
pub use serge_adapter_client::realtime;
pub use serge_adapter_client::{RemoteTransport, SharedRingBuf};
/// The `tokio` runtime native UI tasks and remote transports run on.
#[cfg(not(target_arch = "wasm32"))]
pub use serge_core::runtime;
pub use serge_core::{
    Callback, CellHeader, Cursor, Element, FrameSource, IntoElement, Kind, Loading, PaintCmd,
    PaintCtx, Point, Rect, Role, RouteComponent, RouteParams, ScenePrimitive, TextVariant, View,
    WebAsset, sleep, spawn,
};
pub use serge_macros::{component, render_value, ui, web_asset};
/// Dispatches a macro-checked, capture-free render calculation.
#[doc(hidden)]
#[inline(always)]
pub fn __render_value(f: impl Fn() -> u32 + Copy + 'static) -> u32 {
    #[cfg(all(
        feature = "native-hotpatch",
        debug_assertions,
        target_os = "macos",
        target_arch = "aarch64"
    ))]
    {
        serge_native_hotpatch::evaluate(f)
    }
    #[cfg(not(all(
        feature = "native-hotpatch",
        debug_assertions,
        target_os = "macos",
        target_arch = "aarch64"
    )))]
    {
        f()
    }
}
#[cfg(feature = "ionic")]
pub use serge_web_ionic as ionic;

/// Native system clipboard, file selection, alerts and application data.
#[cfg(all(feature = "native-system", not(target_arch = "wasm32")))]
pub use serge_native_sys as sys;
#[cfg(all(feature = "native-system", not(target_arch = "wasm32")))]
/// Hardware interfaces selected for this native target.
pub mod hw {
    #[cfg(all(feature = "native-camera", feature = "native", target_vendor = "apple"))]
    pub use serge_native_gpu::camera::{
        MetalCamera, MetalCameraFrame, MetalCameraTextures, request_camera_permission,
    };
    #[allow(unused_imports)]
    pub use serge_native_sys::hw::*;
}

/// Native multi-window event loop and window controllers.
#[cfg(all(
    feature = "native",
    not(target_arch = "wasm32"),
    not(any(target_os = "ios", target_os = "android"))
))]
pub mod desktop {
    #[cfg(all(
        feature = "desktop-system",
        any(target_os = "macos", target_os = "windows", target_os = "linux")
    ))]
    pub use serge_platform_desktop::system;
    pub use serge_platform_desktop::{
        DesktopError, Force, NativeEvent, Touch, TouchPhase, WindowEvent, WindowHandle,
        WindowOptions, WindowPlacement, WindowSpec, dpi, run_windows,
    };
}

/// Static widget state to pass across a mobile host bridge.
#[derive(Clone, Debug)]
pub struct PlatformWidget {
    /// Generated widget type selected by the host.
    pub kind: &'static str,
    /// UTF-8 JSON containing the fields referenced by the widget.
    pub state_json: String,
}
impl PlatformWidget {
    #[doc(hidden)]
    pub fn from_fields(
        kind: &'static str,
        fields: impl IntoIterator<Item = (&'static str, hyve::Value)>,
    ) -> Self {
        let value = hyve::Value::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect());
        Self {
            kind,
            state_json: hyve::serde::to_json(&value),
        }
    }
}
/// Native host events for applications embedding platform controls or handling lifecycle.
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub use serge_platform_desktop::{NativeEvent, WindowEvent};
/// Output of an iOS live activity declaration.
pub type LiveActivity = PlatformWidget;
#[cfg(target_os = "ios")]
mod ios_widgets;
/// Apple widget declarations and the native iOS window hosting them.
pub mod ios {
    #[cfg(target_os = "ios")]
    pub use crate::ios_widgets::{end_activity, publish_widget, start_activity, update_activity};
    pub use serge_macros::{home_widget as widget, live_activity};
    #[cfg(all(feature = "native", target_os = "ios"))]
    pub use serge_platform_desktop::{WindowHandle, WindowOptions, WindowSpec, run_windows};
}
/// Android platform widget attributes.
pub mod android {
    #[cfg(target_os = "android")]
    pub use serge_adapter_client::android::initialize_platform_verifier;
    #[cfg(all(feature = "native", target_os = "android"))]
    pub use serge_platform_desktop::AndroidApp;

    /// Starts a Serge application from a NativeActivity entry point.
    #[cfg(all(feature = "native", target_os = "android"))]
    pub fn launch(
        host: AndroidApp,
        app: super::SergeApp,
    ) -> Result<(), Box<dyn std::error::Error>> {
        launch_with_events(host, app, |_| {})
    }

    /// Starts a NativeActivity and observes window, input, resume and suspend events.
    #[cfg(all(feature = "native", target_os = "android"))]
    pub fn launch_with_events(
        host: AndroidApp,
        app: super::SergeApp,
        observer: impl FnMut(super::NativeEvent<'_>) + 'static,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use serge_platform_desktop::{WindowOptions, WindowSpec, run_android};
        initialize_platform_verifier(&host)?;
        let app = app.assemble()?;
        let options = WindowOptions {
            title: app.title.clone(),
            palette: app.palette,
            ..Default::default()
        };
        let scope = app.scope.clone();
        Ok(run_android(
            host,
            WindowSpec::new(options, scope, move || app.element()).on_event(observer),
        )?)
    }

    pub use serge_macros::{glance_widget as widget, ongoing_notification};
}
pub use serge_router::{
    Assembled, AssemblyError, AuthState, Delivery, Destination, Guard, History, MemoryHistory,
    RequireAuth, RouteInfo, Router, SergeApp, UiFeature, back, feature, location, navigate,
};

/// Opt-in bridge for a local webview slot.
#[cfg(feature = "webview")]
pub use serge_adapter_webview as webview;

mod signals;
pub use signals::dev_signal;
#[cfg(target_arch = "wasm32")]
pub use signals::persistent_signal;

/// Runs an app on the current target: a window on desktop, the page on the
/// web.
pub trait Run {
    /// Assembles and runs the app until its window closes (desktop) or for
    /// the page's lifetime (web).
    ///
    /// # Panics
    ///
    /// Panics with the assembly problems when the app is invalid, and on
    /// desktop exits with an error message when no window can be opened.
    fn run(self);
}

impl Run for SergeApp {
    fn run(self) {
        let app = self.assemble().unwrap_or_else(|e| panic!("{e}"));
        #[cfg(not(target_arch = "wasm32"))]
        {
            // `hyve-serge build` runs the app to export its pages
            // (`docs/03-adapters-and-pipeline.md` §3.3).
            if let Some(output) = std::env::var_os(serge_web_ssr::export::OUTPUT_ENV) {
                let request = std::env::var_os(serge_web_ssr::export::REQUEST_ENV);
                if let Err(e) = export::run(
                    app,
                    request.as_deref().map(std::path::Path::new),
                    std::path::Path::new(&output),
                ) {
                    eprintln!("serge page export failed: {e}");
                    std::process::exit(1);
                }
                return;
            }
            #[cfg(feature = "native")]
            {
                let options = serge_platform_desktop::WindowOptions {
                    title: app.title.clone(),
                    palette: app.palette,
                    ..Default::default()
                };
                let scope = app.scope.clone();
                if let Err(e) = serge_platform_desktop::run(options, scope, move || app.element()) {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
            #[cfg(not(feature = "native"))]
            {
                drop(app);
                eprintln!(
                    "error: this build of the app has no native window: serge's `native` feature is off (it only exports the app's pages)"
                );
                std::process::exit(1);
            }
        }
        #[cfg(target_arch = "wasm32")]
        serge_web_dom::run(app);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod export;

/// A file made while exporting (an image drawn for a page, data for a
/// search box), and the URL it is served at: `/assets/<sha256>/<name>`,
/// from its bytes, so the page being rendered can link it
/// (`docs/03-adapters-and-pipeline.md` §3.3, the asset channel). During
/// export the builder hashes it into the bundle; anywhere else (the
/// browser hydrating the page, a native window, a test) only the URL is
/// computed, the same one.
///
/// # Panics
///
/// When `name` is not a plain file name of ASCII letters, digits and
/// `._~-` (the bundle's rule for asset names).
pub fn export_asset(name: &str, bytes: &[u8]) -> String {
    let url = asset_url(name, bytes);
    #[cfg(not(target_arch = "wasm32"))]
    export::record_asset(name, bytes, &url);
    url
}

fn asset_url(name: &str, bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    assert!(
        !name.is_empty()
            && !matches!(name, "." | "..")
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b)),
        "`{name}` is not an asset name: use ASCII letters, digits and `._~-`"
    );
    let mut url = String::from("/assets/");
    for byte in Sha256::digest(bytes) {
        write!(url, "{byte:02x}").expect("formatting into String");
    }
    url.push('/');
    url.push_str(name);
    url
}

/// Lets `hyve build` export a web app's pages from its library, with no
/// executable of its own (`docs/03-adapters-and-pipeline.md` §3.3): name
/// the function that makes the app.
///
/// ```ignore
/// pub fn app() -> SergeApp { SergeApp::new().feature(..) }
///
/// serge::exporter!(app);
/// ```
///
/// It defines the C symbol the builder loads from the library built for
/// the host (`[lib] crate-type = ["cdylib", "rlib"]`, as the web build
/// needs anyway); the wasm build gets nothing. `[package.metadata.serge]
/// export = "<executable>"` names an executable instead.
#[macro_export]
macro_rules! exporter {
    ($app:path) => {
        #[cfg(not(target_arch = "wasm32"))]
        #[doc(hidden)]
        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        /// # Safety
        ///
        /// `request` and `output` are NUL-terminated paths.
        pub unsafe extern "C" fn serge_export_v2(
            request: *const ::core::ffi::c_char,
            output: *const ::core::ffi::c_char,
        ) -> i32 {
            // SAFETY: the builder passes two NUL-terminated paths.
            unsafe { $crate::__private::export_library(|| $app(), request, output) }
        }
    };
}
#[cfg(not(target_arch = "wasm32"))]
pub use serge_web_ssr as ssr;

/// Restores an explicitly exported public model after checking the build and
/// schema identities, archive integrity and model validation. Falls back to
/// the given initial value when the document belongs to another build.
pub fn hydrated<T: hyve::api::Wire + hyve::validate::Validate>(
    key: &str,
    initial: impl FnOnce() -> T,
) -> T {
    #[cfg(target_arch = "wasm32")]
    {
        use base64::Engine;
        let restore = || {
            let expected = option_env!("SERGE_BUILD_ID")?;
            let doc = web_sys::window()?.document()?;
            let node = doc.get_element_by_id(&format!("serge-state-{key}"))?;
            if node.tag_name() != "SCRIPT"
                || node.get_attribute("type").as_deref() != Some("application/octet-stream")
                || node.get_attribute("data-build").as_deref() != Some(expected)
                || node.get_attribute("data-schema")? != format!("{:016x}", T::FINGERPRINT)
            {
                return None;
            }
            let data = node.text_content()?;
            if data.len() > 1_398_104 {
                return None;
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .ok()?;
            if bytes.len() > 1024 * 1024 {
                return None;
            }
            let value = T::from_binary(&bytes).ok()?;
            hyve::validate::Valid::new(value)
                .ok()
                .map(|v| v.into_inner())
        };
        if let Some(value) = restore() {
            return value;
        }
    }
    let _ = key;
    initial()
}

pub use serge_style::{
    Color, ContrastIssue, Fit, Layout, Length, Overflow, Palette, Position, StyleColor, Theme,
    ThemeColor, pct, px, rem, scale,
};

/// `serge.css` of an app with `palette`: theme variables and widget styles
/// for its pages (`docs/03-adapters-and-pipeline.md` §1.1).
pub use serge_core::content;
pub use serge_core::css::stylesheet;

/// The pages `serge-content` compiled from the app's `content/` folder
/// (`docs/01-dx-and-dsl.md` §1 "Markdown 문서"), in the order of their
/// addresses:
///
/// ```ignore
/// // build.rs: fn main() { serge_content::build(); }
/// pub static PAGES: &[serge::content::Page] = serge::content!();
/// ```
#[macro_export]
macro_rules! content {
    () => {
        ::core::include!(::core::concat!(
            ::core::env!("OUT_DIR"),
            "/serge_content.rs"
        ))
    };
}

/// Testing without a window: the native runtime with simulated input
/// (`Headless`).
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod testing {
    pub use serge_native::{Headless, Key};
    pub use serge_native_cpu::{CpuRenderer, Frame};
    pub use serge_native_gpu::{GpuRenderer, Parity, test_renderer as gpu_test_renderer};

    /// Writes `frame` as a binary PPM (any image viewer, `sips`, ImageMagick).
    pub fn write_ppm(frame: &Frame, path: &std::path::Path) -> std::io::Result<()> {
        let mut out = format!("P6\n{} {}\n255\n", frame.width, frame.height).into_bytes();
        for p in frame.rgba.as_chunks::<4>().0 {
            out.extend_from_slice(&p[..3]);
        }
        std::fs::write(path, out)
    }
}

/// Testing in a browser: mount into an element and drive the real DOM.
#[cfg(target_arch = "wasm32")]
pub mod testing {
    pub use serge_web_dom::{Mounted, hydrate, mount, mount_with_theme, page_root};
}

/// Built-in widgets and their style properties.
pub mod widgets {
    pub use serge_core::widgets::*;
}

/// Everything most UI code needs: `use serge::prelude::*;` (next to
/// `use hyve::prelude::*;`).
pub mod prelude {
    pub use crate::dev_signal;
    #[cfg(target_arch = "wasm32")]
    pub use crate::persistent_signal;
    pub use crate::{LiveActivity, PlatformWidget, android, ios};
    // Alignment is `Align::Center` etc.: lowercase constants such as
    // `start`/`end` would turn ordinary `let start = ..` bindings into
    // constant patterns in every file that imports the prelude.
    pub use crate::widgets::{
        Button, Canvas, Card, Checkbox, Code, CodeBlock, Disclosure, Em, Heading, Image, Input,
        Link, List, ListItem, Paragraph, ProgressBar, Prose, SkipLink, Slider, Span, Stack, Strong,
        Styled, Table, TableBody, TableCell, TableHead, TableRow, Text, View, h_stack, v_stack,
    };
    pub use crate::{
        AuthState, Callback, CellHeader, Color, Element, FrameSource, Loading, PaintCtx, Point,
        Rect, RemoteTransport, RequireAuth, Role, Run, SergeApp, SharedRingBuf, TextVariant,
        UiFeature, WebAsset, back, component, feature, location, navigate, px, sleep, spawn, ui,
        web_asset,
    };
    pub use serge_core::{Head, Icon, native, web};
    pub use serge_style::{Align, Fit, Layout, Overflow, Position, StyleColor, ThemeColor, scale};
}

#[doc(hidden)]
pub mod __private {
    #[cfg(not(target_arch = "wasm32"))]
    pub use crate::export::export_library;
    pub use hyve::Value as WidgetValue;
    pub use hyve::state::untrack;
    pub use serge_core::Site;
    pub use serge_core::builder::{
        Build, Children, Const, Dyn, IntoArg, IntoProp, Lit, Set, Sited, Unset, child, element,
        fragment, keyed, region, site,
    };
    pub use serge_core::widgets::Styled;
    pub use serge_core::{Callback, Element, FromView, IntoElement, native, spawn, web};
    pub use serge_style::{pct, px, rem};
}

/// Local CPU, GPU and browser frame producers hosted within a Serge canvas.
pub mod viewport {
    pub use serge_core::viewport::{Extent, Pointer, Viewport};
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    pub use serge_platform_desktop::viewport::{GpuFrame, GpuViewport, wgpu};
    pub use serge_style::StyleProp;
    #[cfg(target_arch = "wasm32")]
    pub use serge_web_dom::WebViewport;
}

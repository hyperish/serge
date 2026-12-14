//! Page export: what an app does when `hyve-serge build` runs it
//! (`docs/03-adapters-and-pipeline.md` §3.3). v2 renders every listed path
//! of the app in one run; v1 (a builder that sets no request) answers the
//! route list or one path's HTML.

use std::cell::RefCell;
use std::ffi::{CStr, c_char};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serge_router::{Assembled, Delivery, MemoryHistory, SergeApp};
use serge_style::Palette;
use serge_web_ssr::export::{
    self, ExportAsset, ExportPage, ExportRequest, ExportResult, canonical_url,
};

/// Answers the builder: v2 when it sent a request, else v1.
pub(crate) fn run(app: Assembled, request: Option<&Path>, output: &Path) -> Result<(), String> {
    match request {
        Some(request) => v2(app, request, output),
        None => v1(
            app,
            std::env::var("SERGE_EXPORT_PATH").ok().as_deref(),
            output,
        )
        .map_err(|e| e.to_string()),
    }
}

/// v1: the `[pattern, guarded]` list, or with `SERGE_EXPORT_PATH` that
/// path's `#serge-root` HTML.
fn v1(app: Assembled, path: Option<&str>, output: &Path) -> std::io::Result<()> {
    let result = if let Some(path) = path {
        let app = app.with_history(Rc::new(MemoryHistory::new(path)));
        serge_web_ssr::render_element(&app.scope, || app.element())
    } else {
        let mut routes = app.routes().collect::<Vec<_>>();
        if app.has_root() && !routes.iter().any(|r| r.0 == "/") {
            routes.push(("/", false));
        }
        serde_json::to_string(&routes)?
    };
    std::fs::write(output, result)
}

fn v2(app: Assembled, request: &Path, output: &Path) -> Result<(), String> {
    let read = std::fs::read(request).map_err(|e| format!("{}: {e}", request.display()))?;
    let request: ExportRequest =
        serde_json::from_slice(&read).map_err(|e| format!("the export request: {e}"))?;
    if request.version != export::VERSION {
        return Err(format!(
            "the builder asks for export v{}; this serge speaks v{}",
            request.version,
            export::VERSION
        ));
    }
    let routes = export::plan(&app.route_info(), &request.ssg, &request.ssr)?;
    let stylesheet = checked_stylesheet(&app.palette)?;
    let sink = request.assets_dir.as_ref().map(|dir| AssetSink {
        dir: PathBuf::from(dir),
        written: Vec::new(),
    });
    SINK.with(|s| *s.borrow_mut() = sink);
    let mut pages = Vec::new();
    for route in &routes {
        for path in &route.paths {
            pages.push(page(&app, &request, Some(path))?);
        }
    }
    pages.push(page(&app, &request, None)?);
    let assets = SINK
        .with(|s| s.borrow_mut().take())
        .map(|s| s.written)
        .unwrap_or_default();
    let result = ExportResult {
        version: export::VERSION,
        routes,
        not_found: app.not_found_delivery().unwrap_or(Delivery::Static),
        pages,
        assets,
        stylesheet: Some(stylesheet),
    };
    let json = serde_json::to_vec(&result).map_err(|e| e.to_string())?;
    std::fs::write(output, json).map_err(|e| format!("{}: {e}", output.display()))
}

/// `serge.css` for `palette`, which the builder links from every page
/// (`docs/03-adapters-and-pipeline.md` §1.1). A palette below WCAG AA
/// fails the export with the pairs that fall short
/// (`docs/01-dx-and-dsl.md` "앱 팔레트").
pub(crate) fn checked_stylesheet(palette: &Palette) -> Result<String, String> {
    let issues = palette.contrast_issues();
    if !issues.is_empty() {
        let list: Vec<_> = issues.iter().map(ToString::to_string).collect();
        return Err(format!(
            "the app's palette fails the WCAG AA contrast check:\n  {}",
            list.join("\n  ")
        ));
    }
    Ok(serge_core::css::stylesheet(palette))
}

/// One page: `path`, or the not-found page (`None`, status 404, noindex),
/// with the head its `Head` nodes give it (§3.4).
fn page(
    app: &Assembled,
    request: &ExportRequest,
    path: Option<&str>,
) -> Result<ExportPage, String> {
    // The not-found page has no address of its own; its location reads
    // `/404`.
    app.set_history(Rc::new(MemoryHistory::new(path.unwrap_or("/404"))));
    let (html, head) = serge_web_ssr::render_page(&app.scope, || match path {
        Some(_) => app.element(),
        None => app.not_found_element(),
    });
    let mut head = head;
    head.noindex |= path.is_none();
    let origin = request.origin.as_deref();
    let canonical = path.and_then(|p| {
        let made = origin.map(|o| canonical_url(o, p, request.trailing_slash));
        head.canonical_url(origin, made)
    });
    let tags = head
        .tags(canonical.as_deref(), origin)
        .map_err(|e| format!("{}: {e}", path.unwrap_or("the not-found page")))?;
    Ok(ExportPage {
        path: path.map(str::to_owned),
        status: if path.is_some() { 200 } else { 404 },
        title: head.title.clone().unwrap_or_else(|| app.title.clone()),
        icon: head.has_icon(),
        head: tags,
        canonical,
        noindex: head.noindex,
        html,
        redirect_from: head.redirect_from,
    })
}

struct AssetSink {
    dir: PathBuf,
    written: Vec<ExportAsset>,
}

thread_local! {
    static SINK: RefCell<Option<AssetSink>> = const { RefCell::new(None) };
}

/// Writes an asset made during an export into the builder's folder and
/// records it (`serge::export_asset`); outside an export, nothing.
pub(crate) fn record_asset(name: &str, bytes: &[u8], url: &str) {
    SINK.with(|s| {
        if let Some(sink) = s.borrow_mut().as_mut()
            && !sink.written.iter().any(|a| a.url() == url)
        {
            let sha256 = serge_web_ssr::digest(bytes);
            let file = format!("{sha256}-{name}");
            if let Err(e) = std::fs::write(sink.dir.join(&file), bytes) {
                panic!("writing the export asset {name}: {e}");
            }
            sink.written.push(ExportAsset {
                name: name.to_owned(),
                file,
                media_type: serge_web_ssr::media_type(name).to_owned(),
                sha256,
            });
        }
    });
}

/// The body of `serge::exporter!`: assembles `app()` and answers the v2
/// request at `request` into `output`. 0 on success; failures are printed.
///
/// # Safety
///
/// `request` and `output` must be NUL-terminated strings that live for the
/// call.
#[allow(unsafe_code)] // The C entry `serge::exporter!` defines for the builder.
pub unsafe fn export_library(
    app: impl FnOnce() -> SergeApp,
    request: *const c_char,
    output: *const c_char,
) -> i32 {
    // SAFETY: the caller passes two NUL-terminated strings.
    let (request, output) = unsafe { (CStr::from_ptr(request), CStr::from_ptr(output)) };
    let export = || -> Result<(), String> {
        let request = request.to_str().map_err(|e| e.to_string())?;
        let output = output.to_str().map_err(|e| e.to_string())?;
        let app = app().assemble().map_err(|e| e.to_string())?;
        run(app, Some(Path::new(request)), Path::new(output))
    };
    // Nothing unwinds into the builder that loaded the library.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(export)) {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => {
            eprintln!("serge page export failed: {e}");
            1
        }
        Err(_) => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::checked_stylesheet;
    use serge_style::{Color, Palette, Theme};

    #[test]
    fn the_stylesheet_is_the_palettes_and_a_weak_palette_fails_the_export() {
        let css = checked_stylesheet(&Palette::DEFAULT).unwrap();
        assert!(css.starts_with(serge_core::css::STYLESHEET_HEADER));
        let weak = Palette {
            light: Theme {
                muted: Color::hex(0xa0a4ab),
                ..Theme::LIGHT
            },
            ..Palette::DEFAULT
        };
        let e = checked_stylesheet(&weak).unwrap_err();
        assert!(
            e.starts_with("the app's palette fails the WCAG AA contrast check:")
                && e.contains("light theme: Muted on Background"),
            "{e}"
        );
    }
}

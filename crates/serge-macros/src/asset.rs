//! `web_asset!("img/hero.png")`: a file of the crate's `web/` folder by the
//! address the web build gives it, with an image's size
//! (`docs/01-dx-and-dsl.md` §1 "콘텐츠 위젯과 head").

use std::path::Path;

use proc_macro2::TokenStream;
use quote::quote;
use sha2::{Digest, Sha256};
use syn::{Error, LitStr, Result};

pub(crate) fn expand(input: TokenStream) -> Result<TokenStream> {
    let path: LitStr = syn::parse2(input).map_err(|e| {
        Error::new(
            e.span(),
            "`web_asset!` takes one string: the file's path in the `web/` folder of this crate (`web_asset!(\"img/hero.png\")`)",
        )
    })?;
    let package = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| Error::new(path.span(), "`web_asset!` needs Cargo's CARGO_MANIFEST_DIR"))?;
    let asset = Asset::read(Path::new(&package), &path.value())
        .map_err(|message| Error::new(path.span(), message))?;
    let file = Path::new(&package).join("web").join(path.value());
    let file = file
        .to_str()
        .ok_or_else(|| Error::new(path.span(), "the crate's folder has a non-UTF-8 name"))?;
    let url = asset.url;
    let size = match asset.size {
        Some((w, h)) => quote!(::core::option::Option::Some((#w, #h))),
        None => quote!(::core::option::Option::None),
    };
    Ok(quote! {{
        // Not in the program: it makes Cargo build again when the file
        // changes.
        const _: &[u8] = ::core::include_bytes!(#file);
        ::serge::WebAsset::__file(#url, #size)
    }})
}

#[derive(Debug, PartialEq)]
struct Asset {
    /// `/assets/<sha256>/<name>`, as `hyve-serge` writes the file
    /// (`serge-web-dev`, `production.rs`).
    url: String,
    size: Option<(u32, u32)>,
}

impl Asset {
    fn read(package: &Path, path: &str) -> std::result::Result<Asset, String> {
        let plain = |part: &str| !part.is_empty() && part != "." && part != "..";
        if path.contains('\\') || !path.split('/').all(plain) {
            return Err(format!(
                "`{path}` is not a path in the `web/` folder of this crate: write it from there with `/` (`img/hero.png`)"
            ));
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let extension = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "js" | "mjs" | "css" | "webmanifest" => {
                return Err(format!(
                    "`web/{path}` has no address yet when the crate compiles: the build rewrites the URLs in scripts, styles and web manifests; name it in `web/index.html`"
                ));
            }
            "html" | "htm" => {
                return Err(format!(
                    "`web/{path}` is a page, not an asset: put it in `public/` and link to its address"
                ));
            }
            _ => {}
        }
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
        {
            return Err(format!(
                "`{name}` is part of a URL: rename the file with ASCII letters, digits, `.`, `_`, `~` and `-` only"
            ));
        }
        let bytes = std::fs::read(package.join("web").join(path)).map_err(|e| {
            if e.kind() != std::io::ErrorKind::NotFound {
                return format!("reading `web/{path}`: {e}");
            }
            if package.join("public").join(path).is_file() {
                return format!(
                    "`{path}` is in `public/`, whose files keep their address: write `WebAsset::new(\"/{path}\")`, with `.with_size(width, height)` for an image, or move the file to `web/`"
                );
            }
            format!("this crate has no file `web/{path}`")
        })?;
        let size = match extension.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" => Some(raster_size(&bytes)),
            "svg" => Some(svg_size(&bytes)),
            _ => None,
        };
        let size = match size {
            Some(None) => {
                return Err(format!(
                    "`web/{path}` is not an image whose size can be read: is it whole, and is `.{extension}` its format?"
                ));
            }
            Some(size) => size,
            None => None,
        };
        let sha: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Ok(Asset {
            url: format!("/assets/{sha}/{name}"),
            size,
        })
    }
}

/// The size a browser draws a raster image at.
fn raster_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let size = imagesize::blob_size(bytes).ok()?;
    let (w, h) = (
        u32::try_from(size.width).ok()?,
        u32::try_from(size.height).ok()?,
    );
    if w == 0 || h == 0 {
        return None;
    }
    // A phone's portrait photo is stored on its side with a note to turn it.
    Some(if (5..=8).contains(&jpeg_orientation(bytes)) {
        (h, w)
    } else {
        (w, h)
    })
}

/// The Exif orientation of a JPEG (1 when it has none).
fn jpeg_orientation(bytes: &[u8]) -> u16 {
    fn find(bytes: &[u8]) -> Option<u16> {
        let mut rest = bytes.strip_prefix(&[0xff, 0xd8])?;
        loop {
            let &[0xff, marker, hi, lo, ..] = rest else {
                return None;
            };
            // The image's own data starts.
            if marker == 0xda {
                return None;
            }
            let length = usize::from(u16::from_be_bytes([hi, lo]));
            let segment = rest.get(4..2 + length)?;
            if marker == 0xe1
                && let Some(tiff) = segment.strip_prefix(b"Exif\0\0")
            {
                return orientation(tiff);
            }
            rest = &rest[2 + length..];
        }
    }
    fn orientation(tiff: &[u8]) -> Option<u16> {
        let little = tiff.starts_with(b"II");
        let u16_at = |at: usize| {
            let b: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
            Some(if little {
                u16::from_le_bytes(b)
            } else {
                u16::from_be_bytes(b)
            })
        };
        let u32_at = |at: usize| {
            let b: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
            Some(if little {
                u32::from_le_bytes(b)
            } else {
                u32::from_be_bytes(b)
            })
        };
        let directory = usize::try_from(u32_at(4)?).ok()?;
        (0..usize::from(u16_at(directory)?))
            .map(|i| directory + 2 + i * 12)
            .find(|at| u16_at(*at) == Some(0x0112))
            .and_then(|at| u16_at(at + 8))
    }
    find(bytes).unwrap_or(1)
}

/// An SVG's size: its root's `width` and `height` in pixels, else its
/// `viewBox`, as a browser takes them.
fn svg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let root = root_attributes(text)?;
    let attribute = |name: &str| {
        let found = root.iter().find(|(n, _)| *n == name);
        found.map(|(_, v)| v.trim())
    };
    let pixels = |v: &str| {
        let n: f32 = v.strip_suffix("px").unwrap_or(v).trim().parse().ok()?;
        (n.is_finite() && n > 0.0).then_some(n)
    };
    let view: Option<Vec<f32>> = attribute("viewBox").and_then(|v| {
        v.split([' ', ',', '\n', '\t', '\r'])
            .filter(|p| !p.is_empty())
            .map(|p| p.parse().ok())
            .collect()
    });
    let view = match view.as_deref() {
        Some(&[_, _, w, h]) if w > 0.0 && h > 0.0 => Some((w, h)),
        _ => None,
    };
    let (width, height) = (
        attribute("width").and_then(pixels),
        attribute("height").and_then(pixels),
    );
    let (w, h) = match (width, height, view) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some((vw, vh))) => (w, w * vh / vw),
        (None, Some(h), Some((vw, vh))) => (h * vw / vh, h),
        (_, _, Some(view)) => view,
        _ => return None,
    };
    let whole = |v: f32| (v.round() as u32).max(1);
    Some((whole(w), whole(h)))
}

/// The attributes of the `<svg>` that starts a document, past its
/// declaration, comments and document type.
fn root_attributes(text: &str) -> Option<Vec<(&str, &str)>> {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        rest = rest.trim_start();
        let end = if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<?") {
            "?>"
        } else if rest.starts_with("<!") {
            // A document type may hold declarations in brackets.
            match (rest.find('['), rest.find('>')) {
                (Some(open), Some(close)) if open < close => "]>",
                _ => ">",
            }
        } else {
            break;
        };
        rest = &rest[rest.find(end)? + end.len()..];
    }
    let mut rest = rest.strip_prefix("<svg")?;
    let mut out = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.starts_with(['>', '/']) || rest.is_empty() {
            return Some(out);
        }
        let (name, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, after) = after[1..].split_once(quote)?;
        out.push((name.trim(), value));
        rest = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("web/img")).unwrap();
        std::fs::create_dir_all(dir.path().join("public")).unwrap();
        dir
    }

    /// A PNG's signature and header.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        out.extend(width.to_be_bytes());
        out.extend(height.to_be_bytes());
        out.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        out
    }

    /// A JPEG's start with an Exif orientation and a frame header.
    fn jpeg(width: u16, height: u16, orientation: u16) -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
        out.extend(b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
        out.extend(orientation.to_be_bytes());
        out.extend([0, 0, 0, 0, 0, 0]);
        out.extend([0xff, 0xc0, 0, 17, 8]);
        out.extend(height.to_be_bytes());
        out.extend(width.to_be_bytes());
        out.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xff, 0xd9]);
        out
    }

    #[test]
    fn a_file_is_its_hash_name_and_size() {
        let dir = package();
        let bytes = png(640, 360);
        std::fs::write(dir.path().join("web/img/hero.png"), &bytes).unwrap();
        let asset = Asset::read(dir.path(), "img/hero.png").unwrap();
        let sha: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(asset.url, format!("/assets/{sha}/hero.png"));
        assert_eq!(asset.size, Some((640, 360)));
        std::fs::write(dir.path().join("web/guide.pdf"), b"%PDF").unwrap();
        assert_eq!(Asset::read(dir.path(), "guide.pdf").unwrap().size, None);
    }

    #[test]
    fn a_photo_on_its_side_has_the_size_it_is_drawn_at() {
        assert_eq!(raster_size(&jpeg(400, 300, 1)), Some((400, 300)));
        assert_eq!(raster_size(&jpeg(400, 300, 6)), Some((300, 400)));
    }

    #[test]
    fn an_svg_has_the_size_of_its_root() {
        let size = |s: &str| svg_size(s.as_bytes());
        assert_eq!(
            size(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 12"/>"#),
            Some((24, 12))
        );
        assert_eq!(
            size(
                "<?xml version=\"1.0\"?>\n<!-- a > b -->\n<!DOCTYPE svg>\n<svg width='48px' viewBox='0,0,24,12'>"
            ),
            Some((48, 24))
        );
        assert_eq!(
            size(r#"<svg width="100%" height="100%" viewBox="0 0 10 20"></svg>"#),
            Some((10, 20))
        );
        // A size inside the drawing is not the drawing's.
        assert_eq!(size(r#"<svg><rect width="5" height="5"/></svg>"#), None);
        assert_eq!(size("<html></html>"), None);
    }

    #[test]
    fn what_cannot_be_an_asset_says_why() {
        let dir = package();
        std::fs::write(dir.path().join("web/broken.png"), b"not a png").unwrap();
        std::fs::write(dir.path().join("web/a b.png"), png(1, 1)).unwrap();
        std::fs::write(dir.path().join("public/og.png"), png(1, 1)).unwrap();
        let error = |path: &str| Asset::read(dir.path(), path).unwrap_err();
        assert_eq!(error("no.png"), "this crate has no file `web/no.png`");
        assert!(error("og.png").contains("is in `public/`"));
        assert!(error("broken.png").contains("not an image"));
        assert!(error("a b.png").contains("rename"));
        assert!(error("app.css").contains("no address yet"));
        assert!(error("page.html").contains("`public/`"));
        for path in [
            "",
            "/a.png",
            "../a.png",
            "img//a.png",
            "img\\a.png",
            "./a.png",
        ] {
            assert!(error(path).contains("is not a path"), "{path}");
        }
        // Nothing that depends on the machine.
        let folder = dir.path().to_str().unwrap();
        for path in ["no.png", "og.png", "broken.png"] {
            assert!(!error(path).contains(folder));
        }
    }
}

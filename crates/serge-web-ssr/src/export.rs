//! Export protocol v2 (`docs/03-adapters-and-pipeline.md` §3.3): what the
//! builder (`hyve-serge build`) asks an app's exporter for, and what the
//! exporter answers, in one run. Both sides read these types.
//!
//! - The builder writes an [`ExportRequest`] to a file and names it in
//!   [`REQUEST_ENV`] (a binary exporter) or passes its path (a library
//!   exporter, `serge::exporter!`).
//! - The exporter writes an [`ExportResult`] to the output file
//!   (`SERGE_EXPORT_OUTPUT` as in v1).
//! - An exporter that knows only v1 ignores the request and writes the v1
//!   JSON array of `[pattern, guarded]`; the builder sees the array and
//!   goes back to v1 (one process per path, no head or status).

use serde::{Deserialize, Serialize};
use serge_router::{Delivery, Pattern, RouteInfo};

/// The protocol version this crate speaks.
pub const VERSION: u16 = 2;

/// The variable that names the request file for a binary exporter.
pub const REQUEST_ENV: &str = "SERGE_EXPORT_REQUEST";

/// The variable that names the output file (v1 and v2).
pub const OUTPUT_ENV: &str = "SERGE_EXPORT_OUTPUT";

/// The symbol a library exporter defines (`serge::exporter!`):
/// `extern "C" fn(request: *const c_char, output: *const c_char) -> i32`,
/// both NUL-terminated UTF-8 paths; 0 is success.
pub const LIBRARY_SYMBOL: &str = "serge_export_v2";

/// What the builder asks for.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    /// [`VERSION`].
    pub version: u16,
    /// Cargo `ssg` paths: for their pattern they replace the app's listing
    /// (§3.2, 기본값과 Cargo 목록).
    #[serde(default)]
    pub ssg: Vec<String>,
    /// Cargo `ssr` patterns: the host renders them at request time.
    #[serde(default)]
    pub ssr: Vec<String>,
    /// `[package.metadata.serge] site.origin` (`https://hyperish.co`), for
    /// canonical URLs (§3.4).
    #[serde(default)]
    pub origin: Option<String>,
    /// A folder the exporter may write generated files to (the asset
    /// channel); the builder hashes them into `assets[]`.
    #[serde(default)]
    pub assets_dir: Option<String>,
    /// Canonical URLs end with `/` (the static export's `<path>/index.html`
    /// layout, §3.6).
    #[serde(default)]
    pub trailing_slash: bool,
}

/// What the exporter answers.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    /// [`VERSION`].
    pub version: u16,
    /// Every UI route in matching order, as delivered.
    pub routes: Vec<ExportRoute>,
    /// How the not-found page is delivered: the app's, or serge's own
    /// (`static`) when the app has none.
    #[serde(with = "delivery")]
    pub not_found: Delivery,
    /// Every rendered page: one per listed path of a `static` or
    /// `hydrate` route, then the not-found page.
    pub pages: Vec<ExportPage>,
    /// Files the exporter wrote to the request's `assets_dir`.
    #[serde(default)]
    pub assets: Vec<ExportAsset>,
    /// The app's `serge.css` (`serge_core::css::stylesheet` of its
    /// palette), from its own serge so the kind rules match its widgets.
    /// The builder ships it as a hashed asset and links it from every
    /// page's `<head>`, `static` pages included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet: Option<String>,
}

/// A route as delivered.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportRoute {
    /// The pattern.
    pub pattern: String,
    /// Whether a guard covers it.
    pub guarded: bool,
    /// The delivery after the Cargo lists (a listed `csr` route becomes
    /// `hydrate`).
    #[serde(with = "delivery")]
    pub delivery: Delivery,
    /// Rendered at request time (Cargo `ssr`), apart from `delivery`.
    #[serde(default)]
    pub ssr: bool,
    /// The concrete paths rendered for a `static` or `hydrate` route.
    #[serde(default)]
    pub paths: Vec<String>,
}

/// One rendered page.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportPage {
    /// The path; `None` for the not-found page, which has no address of its
    /// own.
    pub path: Option<String>,
    /// 200, or 404 for the not-found page.
    pub status: u16,
    /// The page's `<title>` text (the page's `Head`, else the app's title).
    pub title: String,
    /// The other `<head>` tags, escaped and ready to insert (§3.4).
    #[serde(default)]
    pub head: String,
    /// Whether `head` links an icon (`rel="icon"`), so the builder drops the
    /// shell's empty one.
    #[serde(default)]
    pub icon: bool,
    /// The canonical absolute URL, when there is an origin or the page set
    /// one.
    #[serde(default)]
    pub canonical: Option<String>,
    /// Whether the page asked not to be indexed (the not-found page always).
    #[serde(default)]
    pub noindex: bool,
    /// The HTML inside `#serge-root`.
    pub html: String,
    /// Old paths that redirect here with 301 (a static export's
    /// `_redirects`).
    #[serde(default)]
    pub redirect_from: Vec<String>,
}

/// A file the exporter generated.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportAsset {
    /// The file name in the URL (`og-home.png`).
    pub name: String,
    /// Its path relative to the request's `assets_dir`.
    pub file: String,
    /// Its media type.
    pub media_type: String,
    /// Lowercase hexadecimal SHA-256 of its bytes; the builder checks it.
    pub sha256: String,
}

impl ExportAsset {
    /// The URL the bundle serves it at: `/assets/<sha256>/<name>`, known
    /// before the build so a page can link it.
    pub fn url(&self) -> String {
        format!("/assets/{}/{}", self.sha256, self.name)
    }
}

mod delivery {
    use serde::{Deserialize, Deserializer, Serializer};
    use serge_router::Delivery;

    pub fn serialize<S: Serializer>(d: &Delivery, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(d.as_str())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Delivery, D::Error> {
        let name = String::deserialize(d)?;
        Delivery::parse(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown delivery `{name}`")))
    }
}

/// The routes as delivered, from the app's routes and the Cargo lists
/// (`docs/03-adapters-and-pipeline.md` §3.2). The exporter renders what
/// this returns; every rule that fails a build is here.
pub fn plan(
    routes: &[RouteInfo],
    ssg: &[String],
    ssr: &[String],
) -> Result<Vec<ExportRoute>, String> {
    let patterns = routes
        .iter()
        .map(|r| Pattern::parse(&r.pattern))
        .collect::<Result<Vec<_>, _>>()?;
    // Cargo `ssg` paths go to the first route that matches them.
    let mut overrides: Vec<Vec<String>> = vec![Vec::new(); routes.len()];
    for path in ssg {
        let Some(i) = patterns.iter().position(|p| p.matches(path).is_some()) else {
            return Err(format!("ssg contains `{path}`, which no app route matches"));
        };
        overrides[i].push(path.clone());
    }
    for pattern in ssr {
        if !routes.iter().any(|r| &r.pattern == pattern) {
            return Err(format!(
                "ssr contains `{pattern}`, which is not an app route"
            ));
        }
    }
    let mut out = Vec::with_capacity(routes.len());
    let mut taken = std::collections::BTreeMap::<String, String>::new();
    for (i, (route, listed)) in routes.iter().zip(overrides).enumerate() {
        let pattern = &patterns[i];
        let server_rendered = ssr.contains(&route.pattern);
        let from_cargo = !listed.is_empty();
        if server_rendered && route.delivery == Delivery::Static {
            return Err(format!(
                "`{}` is a static route, so it cannot be rendered at request time (ssr): the wasm build has no route to hydrate it",
                route.pattern
            ));
        }
        if server_rendered && from_cargo {
            return Err(format!(
                "`{}` is in ssr and has paths in ssg; choose one",
                route.pattern
            ));
        }
        let delivery = match (route.delivery, from_cargo) {
            (Delivery::Csr, true) => Delivery::Hydrate,
            (d, _) => d,
        };
        let prerendered = !server_rendered && delivery != Delivery::Csr;
        let mut paths = Vec::new();
        if prerendered {
            if route.guarded {
                return Err(format!(
                    "cannot generate protected route `{}` as static HTML",
                    route.pattern
                ));
            }
            paths = if from_cargo {
                listed
            } else if let Some(listed) = &route.paths {
                listed.clone()
            } else if !route.pattern.contains('{') {
                vec![route.pattern.clone()]
            } else {
                return Err(format!(
                    "`{}` has parameters and is delivered as `{}`: list its paths with `.paths(..)` or in ssg",
                    route.pattern,
                    delivery.as_str()
                ));
            };
            for path in &paths {
                if pattern.matches(path).is_none() {
                    return Err(format!(
                        "`{path}` is listed for `{}` but does not match it",
                        route.pattern
                    ));
                }
                if let Some(earlier) = patterns[..i].iter().position(|p| p.matches(path).is_some())
                {
                    return Err(format!(
                        "`{path}` is listed for `{}`, but the earlier route `{}` matches it",
                        route.pattern, routes[earlier].pattern
                    ));
                }
                if let Some(other) = taken.insert(path.clone(), route.pattern.clone()) {
                    return Err(format!(
                        "`{path}` is listed twice (for `{other}` and `{}`)",
                        route.pattern
                    ));
                }
            }
        }
        out.push(ExportRoute {
            pattern: route.pattern.clone(),
            guarded: route.guarded,
            delivery,
            ssr: server_rendered,
            paths,
        });
    }
    Ok(out)
}

/// The canonical absolute URL of `path` under `origin`
/// (`https://hyperish.co` + `/docs/install`): the query is dropped and so
/// is a trailing slash (`/` stays), unless `trailing_slash` (the static
/// export's `<path>/index.html` layout) asks for one.
pub fn canonical_url(origin: &str, path: &str, trailing_slash: bool) -> String {
    let origin = origin.trim_end_matches('/');
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        format!("{origin}/")
    } else if trailing_slash {
        format!("{origin}{trimmed}/")
    } else {
        format!("{origin}{trimmed}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(pattern: &str, delivery: Delivery, paths: Option<&[&str]>) -> RouteInfo {
        RouteInfo {
            pattern: pattern.into(),
            guarded: false,
            delivery,
            paths: paths.map(|p| p.iter().map(|s| s.to_string()).collect()),
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn modes_and_listings_become_pages() {
        let routes = [
            route("/", Delivery::Static, None),
            route(
                "/docs/{page}",
                Delivery::Static,
                Some(&["/docs/a", "/docs/b"]),
            ),
            route("/search", Delivery::Hydrate, None),
            route("/app", Delivery::Csr, None),
            route("/notes/{id}", Delivery::Csr, None),
        ];
        let out = plan(&routes, &[], &[]).unwrap();
        let paths: Vec<_> = out.iter().map(|r| (r.delivery, r.paths.clone())).collect();
        assert_eq!(
            paths,
            [
                (Delivery::Static, s(&["/"])),
                (Delivery::Static, s(&["/docs/a", "/docs/b"])),
                (Delivery::Hydrate, s(&["/search"])),
                (Delivery::Csr, vec![]),
                (Delivery::Csr, vec![]),
            ]
        );
    }

    #[test]
    fn cargo_lists_override_the_code() {
        let routes = [
            route("/", Delivery::Csr, None),
            route("/docs/{page}", Delivery::Static, Some(&["/docs/a"])),
            route("/projects", Delivery::Csr, None),
        ];
        let out = plan(&routes, &s(&["/", "/docs/z"]), &s(&["/projects"])).unwrap();
        // A listed csr route is hydrated; ssg replaces the code's listing;
        // ssr leaves the delivery as it is.
        assert_eq!(
            (out[0].delivery, out[0].paths.clone()),
            (Delivery::Hydrate, s(&["/"]))
        );
        assert_eq!(out[1].paths, s(&["/docs/z"]));
        assert!(out[2].ssr && out[2].paths.is_empty());
        // The playground's `ssg = ["/"]` builds as before.
        let out = plan(&[route("/", Delivery::Csr, None)], &s(&["/"]), &[]).unwrap();
        assert_eq!(out[0].paths, s(&["/"]));
    }

    #[test]
    fn what_cannot_be_built_fails_with_the_reason() {
        let unlisted = plan(&[route("/docs/{page}", Delivery::Static, None)], &[], &[]);
        assert!(unlisted.unwrap_err().contains("list its paths"));
        let mut guarded = route("/admin", Delivery::Hydrate, None);
        guarded.guarded = true;
        assert!(
            plan(&[guarded], &[], &[])
                .unwrap_err()
                .contains("protected")
        );
        let static_ssr = plan(&[route("/", Delivery::Static, None)], &[], &s(&["/"]));
        assert!(static_ssr.unwrap_err().contains("static route"));
        let both = plan(
            &[route("/p/{id}", Delivery::Csr, None)],
            &s(&["/p/1"]),
            &s(&["/p/{id}"]),
        );
        assert!(both.unwrap_err().contains("choose one"));
        let stray = plan(&[route("/", Delivery::Csr, None)], &s(&["/x"]), &[]);
        assert!(stray.unwrap_err().contains("no app route"));
        let stray = plan(&[route("/", Delivery::Csr, None)], &[], &s(&["/x"]));
        assert!(stray.unwrap_err().contains("not an app route"));
        let wrong = plan(
            &[route("/docs/{p}", Delivery::Static, Some(&["/blog/a"]))],
            &[],
            &[],
        );
        assert!(wrong.unwrap_err().contains("does not match"));
        let shadowed = plan(
            &[
                route("/docs/a", Delivery::Csr, None),
                route("/docs/{p}", Delivery::Static, Some(&["/docs/a"])),
            ],
            &[],
            &[],
        );
        assert!(shadowed.unwrap_err().contains("earlier route `/docs/a`"));
    }

    #[test]
    fn canonical_urls_drop_queries_and_trailing_slashes() {
        let o = "https://hyperish.co/";
        assert_eq!(canonical_url(o, "/", false), "https://hyperish.co/");
        assert_eq!(
            canonical_url(o, "/docs/", false),
            "https://hyperish.co/docs"
        );
        assert_eq!(
            canonical_url(o, "/docs?x=1", false),
            "https://hyperish.co/docs"
        );
        assert_eq!(canonical_url(o, "/docs", true), "https://hyperish.co/docs/");
        assert_eq!(canonical_url(o, "/", true), "https://hyperish.co/");
    }

    #[test]
    fn results_round_trip_as_camel_case_json() {
        let r = ExportResult {
            version: VERSION,
            routes: vec![ExportRoute {
                pattern: "/".into(),
                guarded: false,
                delivery: Delivery::Static,
                ssr: false,
                paths: s(&["/"]),
            }],
            not_found: Delivery::Static,
            pages: vec![ExportPage {
                path: Some("/".into()),
                status: 200,
                title: "Home".into(),
                redirect_from: s(&["/old"]),
                ..Default::default()
            }],
            assets: vec![],
            stylesheet: Some(":root {}".into()),
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"notFound\":\"static\"") && json.contains("\"redirectFrom\""));
        assert_eq!(serde_json::from_str::<ExportResult>(&json).unwrap(), r);
        assert!(
            serde_json::from_str::<ExportResult>(&json.replace("\"static\"", "\"ssg\"")).is_err()
        );
    }
}

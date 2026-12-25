//! `[package.metadata.serge] site = { origin = "https://hyperish.co" }`: an
//! app served as a static site (`docs/03-adapters-and-pipeline.md` §3.4,
//! §3.6).

use crate::{Error, Package};

/// What the app's `site` table says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// The canonical origin, without a trailing slash
    /// (`https://hyperish.co`).
    pub origin: String,
    /// `trailing_slash = true`: the static export writes `/docs` as
    /// `docs/index.html` and its canonical address as `/docs/`; by default
    /// `docs.html` and `/docs` (`docs/03-adapters-and-pipeline.md` §3.6).
    pub trailing_slash: bool,
    /// `link_hosts = ["github.com"]`: the only other hosts a page may link
    /// to. Any host when it is not written.
    pub link_hosts: Option<Vec<String>>,
    /// `search = true`: the static export has a Pagefind index of its
    /// documents under `/pagefind/`.
    pub search: bool,
}

/// The app's `site` table, if it has one.
pub fn site(package: &Package) -> Result<Option<Site>, Error> {
    let Some(value) = package.delivery.get("site") else {
        return Ok(None);
    };
    let bad = |why: &str| {
        Error::new(format!(
            "`{}`: [package.metadata.serge] site {why}",
            package.name
        ))
        .hint("write `site = { origin = \"https://example.com\" }`")
    };
    let table = value.as_object().ok_or_else(|| bad("must be a table"))?;
    for key in table.keys() {
        if !["origin", "trailing_slash", "link_hosts", "search"].contains(&key.as_str()) {
            return Err(bad(&format!("has an unknown key `{key}`")));
        }
    }
    let flag = |key: &str| match table.get(key) {
        None => Ok(false),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| bad(&format!("`{key}` must be `true` or `false`"))),
    };
    let link_hosts = match table.get("link_hosts") {
        None => None,
        Some(hosts) => {
            let hosts = hosts.as_array().map(|hosts| {
                hosts
                    .iter()
                    .map(|h| h.as_str().filter(|h| is_host(h)).map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
            });
            Some(hosts.flatten().ok_or_else(|| {
                bad("`link_hosts` must be a list of host names (`[\"github.com\"]`)")
            })?)
        }
    };
    let origin = table
        .get("origin")
        .and_then(|o| o.as_str())
        .ok_or_else(|| bad("needs `origin`, the site's canonical address"))?;
    Ok(Some(Site {
        origin: parse_origin(origin).map_err(|why| bad(&format!("origin `{origin}` {why}")))?,
        trailing_slash: flag("trailing_slash")?,
        link_hosts,
        search: flag("search")?,
    }))
}

/// `scheme://host[:port]` with `http` or `https`, an optional `/` at the end
/// and nothing else; returned without the `/`.
fn parse_origin(origin: &str) -> Result<String, &'static str> {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .ok_or("must start with `https://` (or `http://`)")?;
    let host = rest.strip_suffix('/').unwrap_or(rest);
    if host.is_empty() {
        return Err("has no host");
    }
    if host.contains(['/', '?', '#', '@', ' ', '\\']) || host.chars().any(char::is_control) {
        return Err("must be only a scheme and a host, with no path, query or user");
    }
    Ok(origin.trim_end_matches('/').to_owned())
}

/// `docs.rs`: no scheme, port or path, in lowercase.
fn is_host(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(site: serde_json::Value) -> Package {
        Package {
            delivery: serde_json::json!({ "site": site }),
            name: "site".into(),
            dir: ".".into(),
            lib_name: None,
            cdylib: false,
            web: true,
            desktop: None,
            bins: Vec::new(),
            features: Vec::new(),
        }
    }

    #[test]
    fn origins_are_read_without_a_trailing_slash() {
        for (given, read) in [
            ("https://hyperish.co", "https://hyperish.co"),
            ("https://hyperish.co/", "https://hyperish.co"),
            ("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
        ] {
            let s = site(&package(serde_json::json!({ "origin": given }))).unwrap();
            assert_eq!(s.unwrap().origin, read);
        }
    }

    #[test]
    fn the_trailing_slash_layout_is_chosen_in_the_table() {
        let read = |v| site(&package(v)).unwrap().unwrap().trailing_slash;
        assert!(!read(serde_json::json!({ "origin": "https://a.co" })));
        assert!(read(
            serde_json::json!({ "origin": "https://a.co", "trailing_slash": true })
        ));
    }

    #[test]
    fn hosts_and_search_are_read() {
        let read = |v| site(&package(v)).unwrap().unwrap();
        let bare = read(serde_json::json!({ "origin": "https://a.co" }));
        assert_eq!((bare.link_hosts, bare.search), (None, false));
        let full = read(
            serde_json::json!({ "origin": "https://a.co", "link_hosts": ["docs.rs"], "search": true }),
        );
        assert_eq!(full.link_hosts.unwrap(), ["docs.rs"]);
        assert!(full.search);
    }

    #[test]
    fn other_values_are_errors_that_say_what_to_write() {
        for bad in [
            serde_json::json!("https://hyperish.co"),
            serde_json::json!({}),
            serde_json::json!({ "origin": "hyperish.co" }),
            serde_json::json!({ "origin": "https://hyperish.co/docs" }),
            serde_json::json!({ "origin": "https://" }),
            serde_json::json!({ "origin": "https://a.co", "base": "/" }),
            serde_json::json!({ "origin": "https://a.co", "trailing_slash": "yes" }),
            serde_json::json!({ "origin": "https://a.co", "search": "pagefind" }),
            serde_json::json!({ "origin": "https://a.co", "link_hosts": "docs.rs" }),
            serde_json::json!({ "origin": "https://a.co", "link_hosts": ["https://docs.rs"] }),
            serde_json::json!({ "origin": "https://a.co", "link_hosts": ["Docs.rs"] }),
        ] {
            let e = site(&package(bad.clone())).unwrap_err();
            assert!(e.to_string().contains("site = { origin"), "{bad}: {e}");
        }
    }
}

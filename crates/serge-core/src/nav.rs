//! Navigation hook: `Link` and `navigate()` ask the router installed for
//! this UI thread to open a path.

use std::cell::RefCell;
use std::rc::Rc;

type Navigator = Rc<dyn Fn(&str)>;
type RouteCheck = Rc<dyn Fn(&str) -> bool>;
type Opener = Rc<dyn Fn(&str)>;

thread_local! {
    static NAVIGATOR: RefCell<Option<Navigator>> = const { RefCell::new(None) };
    static ROUTE_CHECK: RefCell<Option<RouteCheck>> = const { RefCell::new(None) };
    static OPENER: RefCell<Option<Opener>> = const { RefCell::new(None) };
}

/// Installs the router's navigation function (the router does this when the
/// app starts).
pub fn set_navigator(f: Rc<dyn Fn(&str)>) {
    NAVIGATOR.with(|n| *n.borrow_mut() = Some(f));
}

/// Opens `path` (`/projects/7?tab=a`) in the app's router. Without a router
/// (no routes) it does nothing.
pub fn navigate(path: &str) {
    let f = NAVIGATOR.with(|n| n.borrow().clone());
    if let Some(f) = f {
        f(path);
    }
}

/// Installs the router's answer to [`draws`] (the router does this when the
/// app starts).
pub fn set_route_check(f: Rc<dyn Fn(&str) -> bool>) {
    ROUTE_CHECK.with(|c| *c.borrow_mut() = Some(f));
}

/// Whether the app's router draws `address` (`/projects/7?tab=a`) in this
/// client: a route of the client matches it (`docs/03-adapters-and-pipeline.md`
/// §1.1, 링크 활성화). `false` without a router. The web target routes a
/// link click only to such an address and leaves every other click to the
/// browser.
pub fn draws(address: &str) -> bool {
    let f = ROUTE_CHECK.with(|c| c.borrow().clone());
    f.is_some_and(|f| f(address))
}

/// Installs what [`open_url`] calls: the OS's browser on native targets
/// (the desktop platform installs it), a recorder in headless tests.
pub fn set_url_opener(f: Rc<dyn Fn(&str)>) {
    OPENER.with(|o| *o.borrow_mut() = Some(f));
}

/// Opens an `http` or `https` URL outside the app, with what
/// [`set_url_opener`] installed. Without an opener, or for any other value,
/// it does nothing.
pub fn open_url(url: &str) {
    if !is_web_url(url) {
        return;
    }
    let f = OPENER.with(|o| o.borrow().clone());
    if let Some(f) = f {
        f(url.trim_matches(|c: char| c <= ' '));
    }
}

/// Whether the browser would read the scheme `http` or `https` from `to`
/// (cleaned as [`link_href`] cleans it): an address outside the app that a
/// native target opens in the OS's browser.
pub fn is_web_url(to: &str) -> bool {
    link_href(to)
        .and_then(|h| url_scheme(&h))
        .is_some_and(|s| s == "http" || s == "https")
}

/// Whether `to` names no address of the app: it has a scheme (`https:`,
/// `mailto:`, `javascript:`) or is only a fragment (`#top`). Values like
/// `notes/1`, `/projects/7` and `?tab=a` are app addresses.
pub fn leaves_app(to: &str) -> bool {
    match link_href(to) {
        Some(h) => h.starts_with('#') || url_scheme(&h).is_some(),
        None => true,
    }
}

/// The `href` a `Link` to `to` gets on the web, or `None` when the browser
/// would read a scheme other than `http`, `https`, `mailto` or `tel` from
/// it (`javascript:`, `data:`, `blob:`, …); such a link renders without an
/// `href`. Values without a scheme (`notes/1`, `/projects/7`, `?tab=a`,
/// `#top`) are kept. Server rendering and the DOM both call this, so the
/// value is the same before and after hydration.
///
/// The value is cleaned as the WHATWG URL parser does before it reads the
/// scheme: leading and trailing C0 controls and spaces are removed, and so
/// is every tab, LF and CR. Like a browser, `a:b` has the scheme `a`; write
/// `./a:b` for the relative path.
pub fn link_href(to: &str) -> Option<String> {
    let cleaned: String = to
        .trim_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    match url_scheme(&cleaned) {
        None => Some(cleaned),
        Some(s) if ["http", "https", "mailto", "tel"].contains(&s.as_str()) => Some(cleaned),
        Some(_) => None,
    }
}

/// The lowercased scheme of an already cleaned URL string, or `None` when
/// the URL parser's scheme state ends without a `:` (a relative URL).
fn url_scheme(url: &str) -> Option<String> {
    let mut chars = url.chars();
    let first = chars.next().filter(char::is_ascii_alphabetic)?;
    let mut scheme = String::from(first.to_ascii_lowercase());
    for c in chars {
        match c {
            ':' => return Some(scheme),
            c if c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.') => {
                scheme.push(c.to_ascii_lowercase());
            }
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{is_web_url, leaves_app, link_href};

    #[test]
    fn web_urls_and_app_addresses() {
        for to in ["https://example.com/", " HTTP://x/\t", "ht\ttps://x"] {
            assert!(is_web_url(to), "{to:?}");
            assert!(leaves_app(to), "{to:?}");
        }
        for to in [
            "mailto:a@example.com",
            "tel:1",
            "javascript:x",
            "#top",
            "a:b",
        ] {
            assert!(!is_web_url(to), "{to:?}");
            assert!(leaves_app(to), "{to:?}");
        }
        for to in ["/projects/7", "notes/1", "?tab=a", "./a:b", ""] {
            assert!(!is_web_url(to), "{to:?}");
            assert!(!leaves_app(to), "{to:?}");
        }
    }

    #[test]
    fn relative_and_web_targets_are_kept() {
        for to in [
            "about",
            "notes/1",
            "./a:b",
            "/projects/7?tab=files",
            "?tab=a",
            "#top",
            "",
            "//example.com/x",
            "https://example.com/",
            "HTTP://example.com/",
            "mailto:a@example.com",
            "tel:+1-555-0100",
        ] {
            assert_eq!(link_href(to).as_deref(), Some(to), "{to:?}");
        }
    }

    #[test]
    fn the_value_is_cleaned_like_the_url_parser() {
        assert_eq!(link_href("  /a\tb\n\r ").as_deref(), Some("/ab"));
        assert_eq!(
            link_href("\u{0}\u{1f}notes/1\u{0}").as_deref(),
            Some("notes/1")
        );
        assert_eq!(link_href("ht\ttp:/x").as_deref(), Some("http:/x"));
        // Not C0 controls or spaces: kept, and the value has no scheme.
        for to in ["\u{a0}javascript:alert(1)", "\u{2028}javascript:alert(1)"] {
            assert_eq!(link_href(to).as_deref(), Some(to), "{to:?}");
        }
        // A character outside the scheme alphabet before `:`: no scheme.
        assert_eq!(link_href("java script:x").as_deref(), Some("java script:x"));
        assert_eq!(
            link_href("javascript\u{0}:x").as_deref(),
            Some("javascript\u{0}:x")
        );
    }

    #[test]
    fn other_schemes_get_no_href() {
        let mut targets: Vec<String> = [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "java\tscr\nipt\r:alert(1)",
            "javascript:alert(1)\u{0} ",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox(1)",
            "blob:https://example.com/0",
            "file:///etc/passwd",
            "filesystem:https://example.com/x",
            "about:blank",
            "intent://x#Intent;end",
            "ms-msdt:/id",
            "a:b",
            "localhost:3000/x",
            "c:/windows",
        ]
        .map(String::from)
        .to_vec();
        targets.extend((0..=0x20u8).map(|b| format!("{}javascript:alert(1)", char::from(b))));
        for to in targets {
            assert_eq!(link_href(&to), None, "{to:?}");
        }
    }
}

//! A page's `<head>` from its `Head { .. }` nodes
//! (`docs/03-adapters-and-pipeline.md` §3.4): collected while the page
//! renders, merged in tree order (the last value of an item wins) and
//! written as escaped tags.

use std::cell::RefCell;
use std::rc::Rc;

use hyve::Scope;
use serge_core::{Element, HeadSink, HeadSpec, Icon, style::Theme};

use crate::render::{escape_html, render_element};

/// Every `Head` of one render, in the order they were built (tree order).
#[derive(Default)]
struct Collector(RefCell<Vec<Rc<HeadSpec>>>);

impl HeadSink for Collector {
    fn add(&self, head: Rc<HeadSpec>) -> u64 {
        let mut all = self.0.borrow_mut();
        all.push(head);
        all.len() as u64
    }

    // A server render builds each `Head` once; its view is only disposed
    // when the render is done, after the head was read.
    fn remove(&self, _: u64) {}
}

/// The merged head of a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageHead {
    /// The title, if any `Head` set one.
    pub title: Option<String>,
    /// The description.
    pub description: Option<String>,
    /// The canonical URL a `Head` gave (absolute, or a path).
    pub canonical: Option<String>,
    /// `og:title`, when set apart from the title.
    pub og_title: Option<String>,
    /// `og:description`, when set apart from the description.
    pub og_description: Option<String>,
    /// `og:image`.
    pub og_image: Option<String>,
    /// `twitter:card`.
    pub twitter_card: Option<String>,
    /// JSON-LD, as the page gave it.
    pub json_ld: Option<String>,
    /// The icon links.
    pub icons: Vec<Icon>,
    /// `theme-color`.
    pub theme_color: Option<String>,
    /// Kept out of search indexes.
    pub noindex: bool,
    /// Old paths redirecting here, each once.
    pub redirect_from: Vec<String>,
}

impl PageHead {
    /// Merges `heads` in order: the last `Head` that names an item sets it.
    pub fn merge<'a>(heads: impl IntoIterator<Item = &'a HeadSpec>) -> PageHead {
        let mut out = PageHead::default();
        for h in heads {
            let set = |slot: &mut Option<String>, v: &Option<String>| {
                if v.is_some() {
                    slot.clone_from(v);
                }
            };
            set(&mut out.title, &h.title);
            set(&mut out.description, &h.description);
            set(&mut out.canonical, &h.canonical);
            set(&mut out.og_title, &h.og_title);
            set(&mut out.og_description, &h.og_description);
            set(&mut out.og_image, &h.og_image);
            set(&mut out.twitter_card, &h.twitter_card);
            set(&mut out.json_ld, &h.json_ld);
            set(&mut out.theme_color, &h.theme_color);
            if !h.icons.is_empty() {
                out.icons.clone_from(&h.icons);
            }
            if let Some(noindex) = h.noindex {
                out.noindex = noindex;
            }
            for from in &h.redirect_from {
                if !out.redirect_from.contains(from) {
                    out.redirect_from.push(from.clone());
                }
            }
        }
        out
    }

    /// Whether the page links an icon of its own (`rel="icon"`).
    pub fn has_icon(&self) -> bool {
        self.icons.iter().any(|i| i.rel == "icon")
    }

    /// The canonical URL: the one a `Head` gave (a path joined to `origin`),
    /// else `default`. A path without an origin has no absolute URL.
    pub fn canonical_url(&self, origin: Option<&str>, default: Option<String>) -> Option<String> {
        match &self.canonical {
            Some(c) if is_absolute(c) => Some(c.clone()),
            Some(c) => origin.map(|o| join(o, c)),
            None => default,
        }
    }

    /// The tags for `<head>`, the title aside (the builder sets `<title>`):
    /// description, canonical, Open Graph, `twitter:card`, JSON-LD, icons,
    /// `theme-color`, robots. `og:url` is `canonical`; relative `og:image`
    /// paths are joined to `origin`. Values are escaped; JSON-LD is checked
    /// to be JSON and every `<` in it is written `<`.
    ///
    /// # Errors
    ///
    /// When the JSON-LD is not JSON.
    pub fn tags(&self, canonical: Option<&str>, origin: Option<&str>) -> Result<String, String> {
        let mut out = String::new();
        let meta = |out: &mut String, key: &str, name: &str, value: &str| {
            out.push_str(&format!(
                "<meta {key}=\"{name}\" content=\"{}\">\n",
                escape_html(value)
            ));
        };
        if let Some(d) = &self.description {
            meta(&mut out, "name", "description", d);
        }
        if let Some(c) = canonical {
            out.push_str(&format!(
                "<link rel=\"canonical\" href=\"{}\">\n",
                escape_html(c)
            ));
        }
        if let Some(t) = self.og_title.as_ref().or(self.title.as_ref()) {
            meta(&mut out, "property", "og:title", t);
        }
        if let Some(d) = self.og_description.as_ref().or(self.description.as_ref()) {
            meta(&mut out, "property", "og:description", d);
        }
        if let Some(c) = canonical {
            meta(&mut out, "property", "og:url", c);
        }
        if let Some(image) = &self.og_image {
            let url = match origin {
                Some(o) if !is_absolute(image) => join(o, image),
                _ => image.clone(),
            };
            meta(&mut out, "property", "og:image", &url);
        }
        if let Some(card) = &self.twitter_card {
            meta(&mut out, "name", "twitter:card", card);
        }
        if let Some(json) = &self.json_ld {
            let value: serde_json::Value = serde_json::from_str(json)
                .map_err(|e| format!("the page's json_ld is not JSON: {e}"))?;
            let text = serde_json::to_string(&value)
                .map_err(|e| e.to_string())?
                .replace('<', "\\u003c");
            out.push_str(&format!(
                "<script type=\"application/ld+json\">{text}</script>\n"
            ));
        }
        for icon in &self.icons {
            out.push_str(&format!(
                "<link rel=\"{}\" href=\"{}\"",
                escape_html(&icon.rel),
                escape_html(&icon.href)
            ));
            if let Some(t) = &icon.media_type {
                out.push_str(&format!(" type=\"{}\"", escape_html(t)));
            }
            if let Some(s) = &icon.sizes {
                out.push_str(&format!(" sizes=\"{}\"", escape_html(s)));
            }
            out.push_str(">\n");
        }
        if let Some(c) = &self.theme_color {
            meta(&mut out, "name", "theme-color", c);
        }
        if self.noindex {
            meta(&mut out, "name", "robots", "noindex");
        }
        Ok(out)
    }
}

fn is_absolute(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

fn join(origin: &str, path: &str) -> String {
    format!(
        "{}/{}",
        origin.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// Renders a page like [`render_element`] and collects its `Head` nodes.
pub fn render_page(
    scope: &Scope,
    theme: &Theme,
    make: impl FnOnce() -> Element,
) -> (String, PageHead) {
    let collector = Rc::new(Collector::default());
    let previous = serge_core::set_head_sink(Some(collector.clone()));
    // Put the previous sink back even if the render panics.
    struct Restore(Option<Option<Rc<dyn HeadSink>>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            serge_core::set_head_sink(self.0.take().flatten());
        }
    }
    let restore = Restore(Some(previous));
    let html = render_element(scope, theme, make);
    drop(restore);
    let heads = collector.0.borrow();
    (html, PageHead::merge(heads.iter().map(|h| &**h)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(f: impl FnOnce(&mut HeadSpec)) -> HeadSpec {
        let mut h = HeadSpec::default();
        f(&mut h);
        h
    }

    #[test]
    fn the_last_head_naming_an_item_wins() {
        let layout = spec(|h| {
            h.title = Some("Hyperish".into());
            h.description = Some("Default".into());
            h.icons = vec![Icon::new("/favicon.svg")];
            h.redirect_from = vec!["/a".into()];
        });
        let page = spec(|h| {
            h.title = Some("Install".into());
            h.noindex = Some(true);
            h.redirect_from = vec!["/a".into(), "/b".into()];
        });
        let merged = PageHead::merge([&layout, &page]);
        assert_eq!(merged.title.as_deref(), Some("Install"));
        assert_eq!(merged.description.as_deref(), Some("Default"));
        assert!(merged.has_icon() && merged.noindex);
        assert_eq!(merged.redirect_from, ["/a", "/b"]);
    }

    #[test]
    fn tags_are_escaped_and_json_ld_cannot_close_its_block() {
        let head = PageHead {
            title: Some("A \"quoted\" <title>".into()),
            description: Some("x & y".into()),
            og_image: Some("/og/docs.png".into()),
            twitter_card: Some("summary_large_image".into()),
            json_ld: Some(r#"{"name": "</script><!--<script>"}"#.into()),
            icons: vec![Icon::new("/favicon.svg").media_type("image/svg+xml")],
            theme_color: Some("#0b0b0f".into()),
            noindex: true,
            ..PageHead::default()
        };
        let canonical = head.canonical_url(
            Some("https://hyperish.co"),
            Some("https://hyperish.co/docs".into()),
        );
        let tags = head
            .tags(canonical.as_deref(), Some("https://hyperish.co"))
            .unwrap();
        for want in [
            r#"<meta name="description" content="x &amp; y">"#,
            r#"<link rel="canonical" href="https://hyperish.co/docs">"#,
            r#"<meta property="og:title" content="A &quot;quoted&quot; &lt;title&gt;">"#,
            r#"<meta property="og:description" content="x &amp; y">"#,
            r#"<meta property="og:url" content="https://hyperish.co/docs">"#,
            r#"<meta property="og:image" content="https://hyperish.co/og/docs.png">"#,
            r#"<meta name="twitter:card" content="summary_large_image">"#,
            "<script type=\"application/ld+json\">{\"name\":\"\\u003c/script>\\u003c!--\\u003cscript>\"}</script>",
            r#"<link rel="icon" href="/favicon.svg" type="image/svg+xml">"#,
            r##"<meta name="theme-color" content="#0b0b0f">"##,
            r#"<meta name="robots" content="noindex">"#,
        ] {
            assert!(tags.contains(want), "missing {want} in\n{tags}");
        }
        assert_eq!(tags.matches("<script").count(), 1, "{tags}");
        let bad = PageHead {
            json_ld: Some("{not json".into()),
            ..PageHead::default()
        };
        assert!(bad.tags(None, None).is_err());
    }

    #[test]
    fn a_canonical_path_joins_the_origin() {
        let head = PageHead {
            canonical: Some("/docs/install".into()),
            ..PageHead::default()
        };
        assert_eq!(
            head.canonical_url(Some("https://hyperish.co/"), None)
                .as_deref(),
            Some("https://hyperish.co/docs/install")
        );
        assert_eq!(head.canonical_url(None, None), None);
        let absolute = PageHead {
            canonical: Some("https://example.com/x".into()),
            ..PageHead::default()
        };
        assert_eq!(
            absolute
                .canonical_url(None, Some("ignored".into()))
                .as_deref(),
            Some("https://example.com/x")
        );
    }

    #[test]
    fn render_page_collects_nested_heads_in_tree_order() {
        use serge_core::builder::{Build, Const};
        let make = || {
            let layout = serge_core::builder::element(|| {
                serge_core::Head::__new()
                    .title(Const("Site"))
                    .description(Const("All"))
            });
            let page = serge_core::builder::region(|| {
                serge_core::Head::__new().title(Const("Page")).build()
            });
            Element::fragment(vec![layout, page])
        };
        let (_, head) = render_page(&Scope::root(), &Theme::LIGHT, make);
        assert_eq!(head.title.as_deref(), Some("Page"));
        assert_eq!(head.description.as_deref(), Some("All"));
        // The sink is put back: a Head outside a render reports nowhere.
        assert!(serge_core::set_head_sink(None).is_none());
    }
}

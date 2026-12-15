//! `Head { .. }` in `ui!`: draws nothing and fills the page's `<head>`
//! (`docs/01-dx-and-dsl.md` "콘텐츠 위젯과 head",
//! `docs/03-adapters-and-pipeline.md` §3.4). Each target installs a
//! [`HeadSink`]: server rendering and export collect every `Head` of a page
//! in tree order; the browser keeps `document.title`; native has none, so
//! `Head` does nothing there.

use std::cell::RefCell;
use std::rc::Rc;

use crate::builder::{Build, IntoArg, PropValue, Sited};
use crate::element::{Element, Site};

/// An icon link of the page (`<link rel="icon" href="..">`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    /// `rel`: `icon`, or `apple-touch-icon`.
    pub rel: String,
    /// The URL, usually a path under `public/` (`/favicon.svg`).
    pub href: String,
    /// `type`, when given (`image/svg+xml`).
    pub media_type: Option<String>,
    /// `sizes`, when given (`32x32`, `any`).
    pub sizes: Option<String>,
}

impl Icon {
    /// `<link rel="icon" href="{href}">`.
    pub fn new(href: impl Into<String>) -> Icon {
        Icon {
            rel: "icon".into(),
            href: href.into(),
            media_type: None,
            sizes: None,
        }
    }

    /// `<link rel="apple-touch-icon" href="{href}">`.
    pub fn apple_touch(href: impl Into<String>) -> Icon {
        Icon {
            rel: "apple-touch-icon".into(),
            ..Icon::new(href)
        }
    }

    /// With `type="{media_type}"`.
    pub fn media_type(mut self, media_type: impl Into<String>) -> Icon {
        self.media_type = Some(media_type.into());
        self
    }

    /// With `sizes="{sizes}"`.
    pub fn sizes(mut self, sizes: impl Into<String>) -> Icon {
        self.sizes = Some(sizes.into());
        self
    }
}

/// What one `Head` sets: only the items it names (`None` and empty lists
/// leave the page's value as an earlier `Head` set it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeadSpec {
    /// `<title>`.
    pub title: Option<String>,
    /// `<meta name="description">`.
    pub description: Option<String>,
    /// The canonical URL: absolute, or a path joined to the site origin.
    /// Without it the build makes one from the origin and the page's path.
    pub canonical: Option<String>,
    /// `og:title` (else the title).
    pub og_title: Option<String>,
    /// `og:description` (else the description).
    pub og_description: Option<String>,
    /// `og:image`: a path under `public/` or an absolute URL.
    pub og_image: Option<String>,
    /// `twitter:card` (`summary`, `summary_large_image`).
    pub twitter_card: Option<String>,
    /// JSON-LD, serialized JSON (checked and escaped when written).
    pub json_ld: Option<String>,
    /// Icon links; a `Head` that names any replaces the earlier list.
    pub icons: Vec<Icon>,
    /// `<meta name="theme-color">`.
    pub theme_color: Option<String>,
    /// `<meta name="robots" content="noindex">`, and no sitemap entry.
    pub noindex: Option<bool>,
    /// Old paths that redirect here with 301 (a static export's
    /// `_redirects`); every `Head`'s list counts.
    pub redirect_from: Vec<String>,
}

/// Where `Head` goes on this target. [`add`](Self::add) gives an id that
/// [`remove`](Self::remove) takes when the `Head` is unmounted or rebuilt.
pub trait HeadSink {
    /// A `Head` was built.
    fn add(&self, head: Rc<HeadSpec>) -> u64;
    /// The `Head` with this id is gone.
    fn remove(&self, id: u64);
}

thread_local! {
    static SINK: RefCell<Option<Rc<dyn HeadSink>>> = const { RefCell::new(None) };
}

/// Installs the sink `Head` reports to on this thread, and returns the one
/// it replaces (server rendering puts that back when the page is done).
pub fn set_head_sink(sink: Option<Rc<dyn HeadSink>>) -> Option<Rc<dyn HeadSink>> {
    SINK.with(|s| std::mem::replace(&mut *s.borrow_mut(), sink))
}

/// `Head { title: "..", description: "..", .. }`.
#[derive(Default)]
#[must_use]
pub struct Head(HeadSpec);

impl Head {
    #[doc(hidden)]
    pub fn __new() -> Head {
        Head::default()
    }

    /// The page title.
    pub fn title(mut self, v: impl IntoArg<String>) -> Self {
        self.0.title = Some(v.into_arg());
        self
    }

    /// The page description (search results, link previews).
    pub fn description(mut self, v: impl IntoArg<String>) -> Self {
        self.0.description = Some(v.into_arg());
        self
    }

    /// The canonical URL, when it is not the site origin and this path.
    pub fn canonical(mut self, v: impl IntoArg<String>) -> Self {
        self.0.canonical = Some(v.into_arg());
        self
    }

    /// The link-preview title, when it is not the page title.
    pub fn og_title(mut self, v: impl IntoArg<String>) -> Self {
        self.0.og_title = Some(v.into_arg());
        self
    }

    /// The link-preview description, when it is not the page description.
    pub fn og_description(mut self, v: impl IntoArg<String>) -> Self {
        self.0.og_description = Some(v.into_arg());
        self
    }

    /// The link-preview image: a path under `public/` or an absolute URL.
    pub fn og_image(mut self, v: impl IntoArg<String>) -> Self {
        self.0.og_image = Some(v.into_arg());
        self
    }

    /// `twitter:card` (`summary`, `summary_large_image`).
    pub fn twitter_card(mut self, v: impl IntoArg<String>) -> Self {
        self.0.twitter_card = Some(v.into_arg());
        self
    }

    /// Structured data: serialized JSON for `<script type="application/ld+json">`.
    pub fn json_ld(mut self, v: impl IntoArg<String>) -> Self {
        self.0.json_ld = Some(v.into_arg());
        self
    }

    /// Icon links (`vec![Icon::new("/favicon.svg").media_type("image/svg+xml")]`).
    pub fn icons(mut self, v: impl IntoArg<Vec<Icon>>) -> Self {
        self.0.icons = v.into_arg();
        self
    }

    /// The browser UI colour (`#0b0b0f`).
    pub fn theme_color(mut self, v: impl IntoArg<String>) -> Self {
        self.0.theme_color = Some(v.into_arg());
        self
    }

    /// Keeps the page out of search indexes and the sitemap.
    pub fn noindex(mut self, v: impl IntoArg<bool>) -> Self {
        self.0.noindex = Some(v.into_arg());
        self
    }

    /// Old paths that should redirect here (`["/docs/old-name"]`).
    pub fn redirect_from(mut self, v: impl IntoArg<Vec<String>>) -> Self {
        self.0.redirect_from = v.into_arg();
        self
    }
}

impl<const N: usize> PropValue<Vec<String>> for [&str; N] {
    fn into_value(self) -> Vec<String> {
        self.iter().map(|s| (*s).to_owned()).collect()
    }
}

impl Sited for Head {
    fn __site(self, _: &'static Site) -> Self {
        self
    }
}

impl Build for Head {
    // Built in a region of its own, so a property that reads a signal
    // reports the new value.
    const REGION: bool = true;

    fn build(self) -> Element {
        if let Some(sink) = SINK.with(|s| s.borrow().clone()) {
            let id = sink.add(Rc::new(self.0));
            hyve::state::on_cleanup(move || sink.remove(id));
        }
        Element::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::{Const, Dyn, Lit};
    use std::cell::RefCell;

    #[derive(Default)]
    struct Log(RefCell<Vec<String>>);

    impl HeadSink for Log {
        fn add(&self, head: Rc<HeadSpec>) -> u64 {
            let mut log = self.0.borrow_mut();
            log.push(format!("+{}", head.title.as_deref().unwrap_or("-")));
            log.len() as u64
        }
        fn remove(&self, id: u64) {
            self.0.borrow_mut().push(format!("-{id}"));
        }
    }

    #[test]
    fn a_head_reports_what_it_names_and_nothing_else() {
        let head = Head::__new()
            .title(Const("Install"))
            .og_image(Lit("/og.png"))
            .noindex(Dyn(|| true))
            .redirect_from(Const(["/old", "/older"]));
        assert_eq!(
            head.0,
            HeadSpec {
                title: Some("Install".into()),
                og_image: Some("/og.png".into()),
                noindex: Some(true),
                redirect_from: vec!["/old".into(), "/older".into()],
                ..HeadSpec::default()
            }
        );
    }

    #[test]
    fn without_a_sink_a_head_does_nothing() {
        assert!(set_head_sink(None).is_none());
        let _ = Head::__new().title(Const("x")).build();
        let log = Rc::new(Log::default());
        set_head_sink(Some(log.clone()));
        let owner = hyve::state::Owner::new();
        let _ = owner.with(|| Head::__new().title(Const("Docs")).build());
        owner.dispose();
        set_head_sink(None);
        assert_eq!(log.0.borrow().as_slice(), ["+Docs", "-1"]);
    }
}

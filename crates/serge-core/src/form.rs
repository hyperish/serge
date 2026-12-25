//! What a widget is beyond its kind, fixed when it is built because it
//! chooses the HTML element or class ([`Form`]), and the values the content
//! widgets take (`docs/01-dx-and-dsl.md` §1 "콘텐츠 위젯과 head").

use std::borrow::Cow;

use serge_style::{StyleProp, scale};

use crate::element::Kind;

/// What a widget means to a screen reader and other tools: `role:
/// Role::Main`. On the web it picks the element of a container (`<main>`,
/// `<nav>`), or is the `role` attribute; on native it is the AccessKit role.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Role {
    /// The page's main content (`<main>`). One per page.
    Main,
    /// Navigation links (`<nav>`).
    Navigation,
    /// The page's header (`<header>`).
    Banner,
    /// The page's footer (`<footer>`).
    ContentInfo,
    /// Content beside the main content (`<aside>`).
    Complementary,
    /// A named part of the page (`<section>`; give it a `label`).
    Region,
    /// A piece that stands on its own (`<article>`).
    Article,
    /// A list drawn by hand. A list with markers is the `List` widget.
    List,
    /// An item of a [`Role::List`].
    ListItem,
    /// A message announced when it changes, after what is being read.
    Status,
    /// A message announced at once.
    Alert,
}

impl Role {
    /// The ARIA role's name.
    pub const fn aria(self) -> &'static str {
        match self {
            Role::Main => "main",
            Role::Navigation => "navigation",
            Role::Banner => "banner",
            Role::ContentInfo => "contentinfo",
            Role::Complementary => "complementary",
            Role::Region => "region",
            Role::Article => "article",
            Role::List => "list",
            Role::ListItem => "listitem",
            Role::Status => "status",
            Role::Alert => "alert",
        }
    }

    /// The element that has this role by itself.
    pub(crate) const fn element(self) -> Option<&'static str> {
        match self {
            Role::Main => Some("main"),
            Role::Navigation => Some("nav"),
            Role::Banner => Some("header"),
            Role::ContentInfo => Some("footer"),
            Role::Complementary => Some("aside"),
            Role::Region => Some("section"),
            Role::Article => Some("article"),
            Role::List | Role::ListItem | Role::Status | Role::Alert => None,
        }
    }
}

/// The part a text plays, from the text scale: `variant: TextVariant::Lead`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TextVariant {
    /// The opening sentence under a title.
    Lead,
    /// Ordinary text.
    #[default]
    Body,
    /// Less important text.
    Small,
    /// A caption, a date, a footnote.
    Caption,
}

/// What a table cell heads: `header: true` is [`CellHeader::Column`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CellHeader {
    /// Its column.
    Column,
    /// Its row.
    Row,
}

/// When an image loads: `loading: Loading::Eager`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Loading {
    /// Near the visible part of the page.
    #[default]
    Lazy,
    /// With the page.
    Eager,
}

/// A file the web build serves (`web_asset!("img/hero.png")`): its URL and,
/// for an image, its own size in pixels. Where text is expected it is the
/// URL.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WebAsset {
    url: Cow<'static, str>,
    size: Option<(u32, u32)>,
}

impl WebAsset {
    /// The file at `url`: one in `public/` (`/og.png`), or on another
    /// server. Add [`with_size`](Self::with_size) for an image.
    pub fn new(url: impl Into<Cow<'static, str>>) -> WebAsset {
        WebAsset {
            url: url.into(),
            size: None,
        }
    }

    /// What `web_asset!` expands to.
    #[doc(hidden)]
    pub const fn __file(url: &'static str, size: Option<(u32, u32)>) -> WebAsset {
        WebAsset {
            url: Cow::Borrowed(url),
            size,
        }
    }

    /// With the image's own size in pixels, so the page keeps its place
    /// while it loads.
    #[must_use]
    pub fn with_size(mut self, width: u32, height: u32) -> WebAsset {
        self.size = Some((width, height));
        self
    }

    /// The URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The image's own size in pixels, when known.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.size
    }
}

impl From<WebAsset> for String {
    fn from(asset: WebAsset) -> String {
        asset.url.into_owned()
    }
}

/// The properties fixed when a widget is built: they choose its HTML
/// element, class or attributes, and its defaults on every target. The web
/// keeps one template per place and form.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Form {
    /// The `role` property.
    pub role: Option<Role>,
    /// A heading's level (1–6); 0 on other widgets.
    pub level: u8,
    /// The `variant` of a text or paragraph.
    pub variant: TextVariant,
    /// Whether a list is numbered.
    pub ordered: bool,
    /// What a table cell heads.
    pub header: Option<CellHeader>,
    /// Whether its children mix text and widgets (`Link { "the " Code {
    /// "hyve" } }`) rather than being one text.
    pub mixed: bool,
}

impl Form {
    /// The style properties this form adds to the kind's own
    /// ([`Kind::base_props`]): a heading's size by level, a text's by
    /// variant. The web writes them as class rules in `serge.css`.
    pub const fn props(self, kind: Kind) -> &'static [StyleProp] {
        match kind {
            Kind::Heading => heading_props(self.level),
            Kind::Text | Kind::Paragraph => self.variant.props(),
            Kind::TableCell if self.header.is_some() => &[StyleProp::FontWeight(600)],
            _ => &[],
        }
    }
}

/// The size and weight of a heading of `level`.
pub(crate) const fn heading_props(level: u8) -> &'static [StyleProp] {
    use StyleProp::{FontSize, FontWeight, LineHeight};
    match level {
        0 | 1 => &[FontSize(scale::TEXT_4XL), FontWeight(700), LineHeight(1.15)],
        2 => &[FontSize(scale::TEXT_2XL), FontWeight(700)],
        3 => &[FontSize(scale::TEXT_XL), FontWeight(600)],
        4 => &[FontSize(scale::TEXT_LG), FontWeight(600)],
        5 => &[FontSize(scale::TEXT_BASE), FontWeight(600)],
        _ => &[FontSize(scale::TEXT_SM), FontWeight(600)],
    }
}

impl TextVariant {
    /// Every variant.
    pub const ALL: [TextVariant; 4] = [
        TextVariant::Lead,
        TextVariant::Body,
        TextVariant::Small,
        TextVariant::Caption,
    ];

    /// The CSS class added to the kind's.
    pub(crate) const fn class(self) -> Option<&'static str> {
        match self {
            TextVariant::Lead => Some("serge-lead"),
            TextVariant::Body => None,
            TextVariant::Small => Some("serge-small"),
            TextVariant::Caption => Some("serge-caption"),
        }
    }

    pub(crate) const fn props(self) -> &'static [StyleProp] {
        use serge_style::{StyleColor, ThemeColor};
        match self {
            TextVariant::Lead => &[
                StyleProp::FontSize(scale::TEXT_XL),
                StyleProp::LineHeight(1.5),
            ],
            TextVariant::Body => &[],
            TextVariant::Small => &[StyleProp::FontSize(scale::TEXT_SM)],
            TextVariant::Caption => &[
                StyleProp::FontSize(scale::TEXT_XS),
                StyleProp::Color(StyleColor::Theme(ThemeColor::Muted, 100)),
            ],
        }
    }
}

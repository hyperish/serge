//! `serge-core` — the target-neutral core of serge: the view tree `ui!`
//! builds ([`Element`]), built-in widgets, view scopes ([`View`]), UI tasks
//! ([`spawn`]), and the drawing contract shared by native renderers
//! ([`ScenePrimitive`]) and the `Canvas` escape hatch ([`PaintCtx`]).

pub mod builder;
pub mod content;
pub mod css;
mod element;
mod form;
pub mod head;
mod nav;
pub mod paint;
mod route;
pub mod shape;
mod target_attrs;
mod view;
mod warn;
pub mod widgets;

pub use element::{
    Attr, AttrValue, Callback, Cursor, Element, Handler, IntoElement, Keyed, KeyedItem, Kind, Node,
    PaintFn, Prop, Site, Widget, key_hash,
};
pub use form::{CellHeader, Form, Loading, Role, TextVariant, WebAsset};
pub use head::{Head, HeadSink, HeadSpec, Icon, set_head_sink};
pub use nav::{
    draws, is_web_url, leaves_app, link_href, navigate, open_url, set_navigator, set_route_check,
    set_url_opener,
};
pub use paint::{FontHandle, FrameSource, Glyph, PaintCmd, PaintCtx, Point, Rect, ScenePrimitive};
pub use route::{FromView, RouteComponent, RouteParams};
pub use shape::{HtmlAttribute, Inner, Part, Shape};
pub use target_attrs::{native, web};
#[cfg(not(target_arch = "wasm32"))]
pub use view::runtime;
pub use view::{
    Executor, LocalFuture, TaskHandle, View, inject, install_executor, sleep, spawn, with_executor,
};

pub use warn::{warn_once, warnings};

pub use serge_style as style;

pub mod viewport;

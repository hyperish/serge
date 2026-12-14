//! `serge-router` — app assembly and typed routing (`docs/01-dx-and-dsl.md`
//! §1, 앱 루트): [`SergeApp`] is the root, [`feature()`] groups provided
//! values, guards and routes, and the router mounts one screen at a time.
//!
//! - A route's component takes only `Ctx<T>`, `Path<T>` and `Query<T>`;
//!   placeholders are `{name}` (`/projects/{id}`).
//! - A feature's scope is created the first time one of its routes is
//!   entered and lives until the app ends; `.provide(|| ..)` runs then,
//!   under the feature's own reactive owner, so its signals survive screen
//!   changes (`docs/04-open-questions.md` #3).
//! - Each screen has its own view: leaving it disposes the view, which
//!   cancels its tasks and in-flight `#[server]` calls.
//! - `RequireAuth` reads [`AuthState`] provided at the app root; it only
//!   redirects and never replaces the server's own checks.

use std::cell::{OnceCell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use hyve::api::Transport;
use hyve::state::{Owner, Signal, signal};
use hyve::{HyveResult, Scope};
use serge_core::builder::region;
use serge_core::style::Palette;
use serge_core::{Element, RouteComponent, RouteParams};

/// Whether the user is signed in, as the UI knows it. Provide it at the app
/// root and update it on sign-in and sign-out; `RequireAuth` reads it.
#[derive(Clone, Copy, Debug)]
pub struct AuthState {
    signed_in: Signal<bool>,
}

impl AuthState {
    /// A state starting as `signed_in`.
    pub fn new(signed_in: bool) -> AuthState {
        AuthState {
            signed_in: signal(signed_in),
        }
    }

    /// Whether signed in (tracked).
    pub fn is_signed_in(&self) -> bool {
        self.signed_in.get()
    }

    /// Records a sign-in or sign-out.
    pub fn set(&self, signed_in: bool) {
        self.signed_in.set(signed_in);
    }
}

/// A screen guard on a feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Guard {
    /// Without a signed-in user, go to the path instead.
    RequireAuth {
        /// Where to send signed-out users.
        redirect: String,
    },
}

/// Screens that need a signed-in user.
#[derive(Debug)]
pub struct RequireAuth;

impl RequireAuth {
    /// Redirects signed-out users to `path` (`RequireAuth::redirect("/login")`).
    pub fn redirect(path: impl Into<String>) -> Guard {
        Guard::RequireAuth {
            redirect: path.into(),
        }
    }
}

type Provider = Rc<dyn Fn(&Scope)>;
type Render = Rc<dyn Fn() -> HyveResult<Element>>;
type Listing = Rc<dyn Fn() -> Vec<String>>;

/// How a route's pages reach the browser (`docs/03-adapters-and-pipeline.md`
/// §3.2, 전달 방식).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delivery {
    /// HTML rendered at build time, with no module script: the page loads no
    /// wasm, and the route is not in the wasm build
    /// ([`UiFeature::static_route`]). Links to it load a new document.
    Static,
    /// HTML rendered at build time that the wasm build then hydrates
    /// ([`UiFeature::hydrate_route`]).
    Hydrate,
    /// The app shell, drawn by the client only ([`UiFeature::route`], the
    /// default).
    Csr,
}

impl Delivery {
    /// `static`, `hydrate` or `csr`, as the specs and export v2 write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Delivery::Static => "static",
            Delivery::Hydrate => "hydrate",
            Delivery::Csr => "csr",
        }
    }

    /// The delivery [`as_str`](Self::as_str) names.
    pub fn parse(name: &str) -> Option<Delivery> {
        match name {
            "static" => Some(Delivery::Static),
            "hydrate" => Some(Delivery::Hydrate),
            "csr" => Some(Delivery::Csr),
            _ => None,
        }
    }
}

struct RouteDecl {
    path: String,
    render: Render,
    delivery: Delivery,
    listing: Option<Listing>,
}

/// A UI feature: values it provides, guards, routes and sub-features.
#[derive(Default)]
pub struct UiFeature {
    provides: Vec<Provider>,
    guards: Vec<Guard>,
    routes: Vec<RouteDecl>,
    features: Vec<UiFeature>,
    /// The last route was a `static` one this (wasm) build leaves out, so a
    /// `.paths(..)` after it is dropped with it.
    last_left_out: bool,
    /// How many `static` routes this (wasm) build left out.
    left_out: usize,
    problems: Vec<String>,
}

impl fmt::Debug for UiFeature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiFeature")
            .field("guards", &self.guards)
            .field(
                "routes",
                &self.routes.iter().map(|r| &r.path).collect::<Vec<_>>(),
            )
            .field("features", &self.features)
            .finish_non_exhaustive()
    }
}

/// A new feature (`serge::feature()`).
pub fn feature() -> UiFeature {
    UiFeature::default()
}

impl UiFeature {
    /// Provides the value `make()` returns to this feature's screens (and
    /// sub-features). It runs once, when the feature is first entered.
    pub fn provide<T: Send + Sync + 'static>(mut self, make: impl Fn() -> T + 'static) -> Self {
        self.provides.push(Rc::new(move |scope: &Scope| {
            scope.provide(make());
        }));
        self
    }

    /// Guards every route of this feature (and its sub-features).
    pub fn wrap(mut self, guard: Guard) -> Self {
        self.guards.push(guard);
        self
    }

    /// Mounts `component` at `path` (`/projects/{id}`), drawn by the
    /// client from the app shell ([`Delivery::Csr`]).
    pub fn route<M>(self, path: &str, component: impl RouteComponent<M>) -> Self {
        self.add(path, component, Delivery::Csr)
    }

    /// Mounts `component` at `path` as HTML rendered at build time that the
    /// wasm build hydrates ([`Delivery::Hydrate`]). A path with parameters
    /// needs its paths listed ([`paths`](Self::paths) or Cargo `ssg`).
    pub fn hydrate_route<M>(self, path: &str, component: impl RouteComponent<M>) -> Self {
        self.add(path, component, Delivery::Hydrate)
    }

    /// Mounts `component` at `path` as HTML rendered at build time with no
    /// wasm ([`Delivery::Static`]). The wasm build leaves the route out, so
    /// neither `component` nor what only it uses is linked into it, and
    /// adding pages does not grow the wasm. A path with parameters needs its
    /// paths listed ([`paths`](Self::paths) or Cargo `ssg`).
    pub fn static_route<M>(mut self, path: &str, component: impl RouteComponent<M>) -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (path, component);
            self.last_left_out = true;
            self.left_out += 1;
            self
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.last_left_out = false;
            self.add(path, component, Delivery::Static)
        }
    }

    /// The concrete paths of the route just added, for a pattern with
    /// parameters (`.static_route("/docs/{page}", Doc).paths(|| ["/docs/install"])`):
    /// the build renders each of them, and other paths of the pattern are
    /// not found. Runs at build time only; the wasm build drops it (the
    /// builder writes the paths of a `hydrate` route into its pages).
    pub fn paths<F, I, P>(mut self, list: F) -> Self
    where
        F: Fn() -> I + 'static,
        I: IntoIterator<Item = P>,
        P: Into<String>,
    {
        if self.routes.is_empty() && !self.last_left_out {
            self.problems
                .push("`.paths(..)` needs a route before it".into());
            return self;
        }
        #[cfg(target_arch = "wasm32")]
        let _ = list;
        #[cfg(not(target_arch = "wasm32"))]
        if !self.last_left_out
            && let Some(route) = self.routes.last_mut()
        {
            route.listing = Some(Rc::new(move || {
                list().into_iter().map(Into::into).collect()
            }));
        }
        self
    }

    fn add<M>(mut self, path: &str, component: impl RouteComponent<M>, delivery: Delivery) -> Self {
        let c = Rc::new(component);
        self.last_left_out = false;
        self.routes.push(RouteDecl {
            path: path.to_owned(),
            render: Rc::new(move || c.render()),
            delivery,
            listing: None,
        });
        self
    }

    /// Adds a sub-feature.
    pub fn feature(mut self, sub: UiFeature) -> Self {
        self.features.push(sub);
        self
    }
}

/// Why an app could not be assembled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssemblyError(pub Vec<String>);

impl fmt::Display for AssemblyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "the serge app is invalid:")?;
        for p in &self.0 {
            writeln!(f, "  - {p}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AssemblyError {}

/// The app root (`SergeApp::new().provide(..).feature(..).run()`).
pub struct SergeApp {
    scope: Scope,
    features: Vec<UiFeature>,
    root: Option<Render>,
    not_found: Option<Render>,
    not_found_delivery: Option<Delivery>,
    layout: Option<Layout>,
    start: String,
    title: String,
    palette: Palette,
}

type Layout = Rc<dyn Fn(Element) -> Element>;

impl fmt::Debug for SergeApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SergeApp")
            .field("title", &self.title)
            .field("features", &self.features)
            .finish_non_exhaustive()
    }
}

impl Default for SergeApp {
    fn default() -> Self {
        Self::new()
    }
}

impl SergeApp {
    /// An empty app.
    pub fn new() -> SergeApp {
        SergeApp {
            scope: Scope::root(),
            features: Vec::new(),
            root: None,
            not_found: None,
            not_found_delivery: None,
            layout: None,
            start: "/".into(),
            title: "serge".into(),
            palette: Palette::DEFAULT,
        }
    }

    /// Wraps every screen: `layout(screen)` is built once, at mount, with
    /// the current screen as the element to place (a navigation bar around
    /// it, say). Without one the screen is the whole app.
    pub fn layout(mut self, layout: impl Fn(Element) -> Element + 'static) -> Self {
        self.layout = Some(Rc::new(layout));
        self
    }

    /// Provides `value` to the whole app.
    pub fn provide<T: Send + Sync + 'static>(self, value: T) -> Self {
        self.scope.provide(value);
        self
    }

    /// The transport `#[server]` calls use (a remote transport, or an
    /// in-process one such as `orbic::InProcess`).
    pub fn transport(self, transport: Arc<dyn Transport>) -> Self {
        hyve::api::provide_transport(&self.scope, transport);
        self
    }

    /// Adds a feature.
    pub fn feature(mut self, f: UiFeature) -> Self {
        self.features.push(f);
        self
    }

    /// The first screen of an app without routes (or shown for `/` when no
    /// route matches it).
    pub fn root<M>(mut self, component: impl RouteComponent<M>) -> Self {
        let c = Rc::new(component);
        self.root = Some(Rc::new(move || c.render()));
        self
    }

    /// The screen for an address no route matches
    /// (`docs/03-adapters-and-pipeline.md` §3.5): the client router draws it
    /// for such an address, and server rendering and export render it with
    /// status 404 (a static export's `404.html`). Without one, serge's own
    /// "Page not found" screen stands in.
    pub fn not_found<M>(self, component: impl RouteComponent<M>) -> Self {
        self.set_not_found(component, Delivery::Csr)
    }

    /// Like [`not_found`](Self::not_found), delivered as HTML the wasm
    /// build hydrates ([`Delivery::Hydrate`]).
    pub fn hydrate_not_found<M>(self, component: impl RouteComponent<M>) -> Self {
        self.set_not_found(component, Delivery::Hydrate)
    }

    /// Like [`not_found`](Self::not_found), delivered as HTML with no wasm
    /// ([`Delivery::Static`]): the wasm build leaves it out, so the client
    /// loads such an address from the server and gets its 404 page.
    pub fn static_not_found<M>(mut self, component: impl RouteComponent<M>) -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = component;
            self.not_found = None;
            self.not_found_delivery = Some(Delivery::Static);
            self
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.not_found = None;
            self.set_not_found(component, Delivery::Static)
        }
    }

    fn set_not_found<M>(mut self, component: impl RouteComponent<M>, delivery: Delivery) -> Self {
        let c = Rc::new(component);
        self.not_found = Some(Rc::new(move || c.render()));
        self.not_found_delivery = Some(delivery);
        self
    }

    /// Where a native app starts (default `/`; the web uses the address).
    pub fn start_path(mut self, path: impl Into<String>) -> Self {
        self.start = path.into();
        self
    }

    /// The window or page title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// The app's colors for the light and the dark theme (default
    /// [`Palette::DEFAULT`]): its brand over the built-in roles. Every
    /// target uses them: the web's `serge.css`, native windows and
    /// headless tests. A production build refuses a palette whose text and
    /// background pairs miss the WCAG AA contrast
    /// ([`Palette::contrast_issues`]).
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }

    /// Checks the app and builds its router.
    pub fn assemble(self) -> Result<Assembled, AssemblyError> {
        let mut problems = Vec::new();
        let mut flat = Vec::new();
        let root_feature = Rc::new(FeatureRt {
            parent: None,
            provides: Vec::new(),
            scope: OnceCell::new(),
        });
        fn walk(
            f: UiFeature,
            parent: &Rc<FeatureRt>,
            guards: &[Guard],
            flat: &mut Vec<FlatRoute>,
            problems: &mut Vec<String>,
            left_out: &mut usize,
        ) {
            let rt = Rc::new(FeatureRt {
                parent: Some(parent.clone()),
                provides: f.provides,
                scope: OnceCell::new(),
            });
            let mut g = guards.to_vec();
            g.extend(f.guards);
            problems.extend(f.problems);
            *left_out += f.left_out;
            for route in f.routes {
                let path = route.path;
                match Pattern::parse(&path) {
                    Ok(pattern) => {
                        if flat
                            .iter()
                            .any(|r: &FlatRoute| r.pattern.source == pattern.source)
                        {
                            problems.push(format!("the route `{path}` is defined twice"));
                        }
                        if route.listing.is_some() && route.delivery == Delivery::Csr {
                            problems.push(format!(
                                "`{path}` lists its paths but is drawn by the client; declare it with `.static_route(..)` or `.hydrate_route(..)`"
                            ));
                        }
                        flat.push(FlatRoute {
                            pattern,
                            render: route.render,
                            feature: rt.clone(),
                            guards: g.clone(),
                            delivery: route.delivery,
                            listing: route.listing,
                            listed: RefCell::new(None),
                        });
                    }
                    Err(e) => problems.push(e),
                }
            }
            for sub in f.features {
                walk(sub, &rt, &g, flat, problems, left_out);
            }
        }
        let mut left_out = 0;
        for f in self.features {
            walk(
                f,
                &root_feature,
                &[],
                &mut flat,
                &mut problems,
                &mut left_out,
            );
        }
        let needs_auth = flat.iter().any(|r| {
            r.guards
                .iter()
                .any(|g| matches!(g, Guard::RequireAuth { .. }))
        });
        if needs_auth && self.scope.get::<AuthState>().is_none() {
            problems.push(
                "`RequireAuth` is used but no `AuthState` is provided; add `.provide(AuthState::new(false))` to the app".into(),
            );
        }
        if flat.is_empty() && self.root.is_none() && left_out == 0 {
            problems.push("the app has no routes and no `.root(..)` screen".into());
        }
        if !problems.is_empty() {
            return Err(AssemblyError(problems));
        }
        let _ = root_feature.scope.set(self.scope.clone());
        let router = Rc::new(Router {
            location: RefCell::new(None),
            start: self.start,
            routes: flat,
            root: self.root,
            not_found: self.not_found,
            not_found_delivery: self.not_found_delivery,
            forced_not_found: std::cell::Cell::new(false),
            app_scope: self.scope.clone(),
            owner: RefCell::new(None),
            history: RefCell::new(None),
        });
        Ok(Assembled {
            scope: self.scope,
            title: self.title,
            palette: self.palette,
            layout: self.layout,
            router,
        })
    }
}

struct FeatureRt {
    parent: Option<Rc<FeatureRt>>,
    provides: Vec<Provider>,
    scope: OnceCell<Scope>,
}

impl FeatureRt {
    /// The feature's scope, created (and its values provided) on first use.
    fn scope(&self, owner: Owner) -> Scope {
        self.scope
            .get_or_init(|| {
                let parent = self
                    .parent
                    .as_ref()
                    .map(|p| p.scope(owner))
                    .expect("the root feature's scope is set at assembly");
                let scope = parent.child();
                let feature_owner = owner.with(Owner::new);
                feature_owner.with(|| {
                    scope.enter(|| {
                        for p in &self.provides {
                            p(&scope);
                        }
                    })
                });
                scope
            })
            .clone()
    }
}

struct FlatRoute {
    pattern: Pattern,
    render: Render,
    feature: Rc<FeatureRt>,
    guards: Vec<Guard>,
    delivery: Delivery,
    listing: Option<Listing>,
    /// On the client, the listed paths of a `hydrate` pattern with
    /// parameters, as the builder wrote them into the page; only they
    /// match.
    listed: RefCell<Option<std::collections::HashSet<String>>>,
}

impl FlatRoute {
    fn matches(&self, path: &str) -> Option<Vec<(String, String)>> {
        let params = self.pattern.matches(path)?;
        if let Some(listed) = &*self.listed.borrow()
            && !listed.contains(normal_path(path))
        {
            return None;
        }
        Some(params)
    }
}

/// `path` without a trailing slash (`/` stays): how listed paths are
/// compared.
fn normal_path(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { "/" } else { trimmed }
}

#[derive(Debug)]
/// A parsed whole-segment UI route pattern.
#[derive(Clone)]
pub struct Pattern {
    source: String,
    segments: Vec<Segment>,
}

#[derive(Debug, Clone)]
enum Segment {
    Fixed(String),
    Param(String),
}

impl Pattern {
    /// Parses a route pattern such as `/projects/{id}`.
    pub fn parse(path: &str) -> Result<Pattern, String> {
        if !path.starts_with('/') {
            return Err(format!("the route `{path}` must start with `/`"));
        }
        let mut segments = Vec::new();
        for s in path.split('/').filter(|s| !s.is_empty()) {
            if let Some(name) = s.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(format!(
                        "`{{{name}}}` in `{path}` is not a placeholder name"
                    ));
                }
                segments.push(Segment::Param(name.to_owned()));
            } else if s.contains(['{', '}']) {
                return Err(format!(
                    "`{s}` in `{path}`: a placeholder takes a whole segment"
                ));
            } else {
                segments.push(Segment::Fixed(s.to_owned()));
            }
        }
        Ok(Pattern {
            source: path.to_owned(),
            segments,
        })
    }

    /// Matches a concrete path, returning its named parameters in declaration order.
    pub fn matches(&self, path: &str) -> Option<Vec<(String, String)>> {
        let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() != self.segments.len() {
            return None;
        }
        let mut params = Vec::new();
        for (seg, part) in self.segments.iter().zip(parts) {
            match seg {
                Segment::Fixed(f) if f == part => {}
                Segment::Fixed(_) => return None,
                Segment::Param(name) => {
                    params.push((name.clone(), hyve::api::params::percent_decode(part).ok()?))
                }
            }
        }
        Some(params)
    }
}

/// Where a navigation target (a `Link`'s `to`, a [`navigate`] argument)
/// leads, as the target reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// An address of this app: a path and query (`/projects/7?tab=a`).
    App(String),
    /// Outside the app: another origin, a scheme such as `mailto:`, an
    /// address with a fragment.
    Outside,
}

/// Where navigation is recorded: the browser history on the web, a stack on
/// native targets.
pub trait History {
    /// The address now.
    fn current(&self) -> String;
    /// A new entry.
    fn push(&self, path: &str);
    /// Replaces the current entry.
    fn replace(&self, path: &str);
    /// Goes back one entry; returns the new address, if any.
    fn back(&self) -> Option<String>;

    /// Where `target` leads. The default, for native targets: a value with a
    /// scheme (`https:`, `mailto:`) or only a fragment (`#top`) is outside,
    /// anything else (`/projects/7`, `notes/1`) an app address.
    fn destination(&self, target: &str) -> Destination {
        if serge_core::leaves_app(target) {
            Destination::Outside
        } else {
            Destination::App(serge_core::link_href(target).unwrap_or_default())
        }
    }

    /// Opens an app address that this client does not draw; returns whether
    /// it left the app for it. The web loads it as a new document (a
    /// `static` page, or the server's 404); the default, for native
    /// targets, stays, and the router draws its not-found screen.
    fn load(&self, address: &str) -> bool {
        let _ = address;
        false
    }

    /// Opens a target outside the app. The default, for native targets:
    /// `http` and `https` URLs in the OS's browser
    /// ([`serge_core::open_url`]); other schemes do nothing.
    fn open_outside(&self, target: &str) {
        serge_core::open_url(target);
    }
}

/// The default history of native targets.
#[derive(Debug, Default)]
pub struct MemoryHistory(RefCell<Vec<String>>);

impl MemoryHistory {
    /// A history starting at `path`.
    pub fn new(path: &str) -> MemoryHistory {
        MemoryHistory(RefCell::new(vec![path.to_owned()]))
    }
}

impl History for MemoryHistory {
    fn current(&self) -> String {
        self.0
            .borrow()
            .last()
            .cloned()
            .unwrap_or_else(|| "/".into())
    }
    fn push(&self, path: &str) {
        self.0.borrow_mut().push(path.to_owned());
    }
    fn replace(&self, path: &str) {
        let mut v = self.0.borrow_mut();
        v.pop();
        v.push(path.to_owned());
    }
    fn back(&self) -> Option<String> {
        let mut v = self.0.borrow_mut();
        if v.len() > 1 {
            v.pop();
        }
        v.last().cloned()
    }
}

/// The router of a running app.
pub struct Router {
    location: RefCell<Option<Signal<String>>>,
    start: String,
    routes: Vec<FlatRoute>,
    root: Option<Render>,
    not_found: Option<Render>,
    not_found_delivery: Option<Delivery>,
    /// Export renders the not-found screen whatever the address.
    forced_not_found: std::cell::Cell<bool>,
    app_scope: Scope,
    owner: RefCell<Option<Owner>>,
    history: RefCell<Option<Rc<dyn History>>>,
}

impl fmt::Debug for Router {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Router").finish_non_exhaustive()
    }
}

impl Router {
    fn location(&self) -> Signal<String> {
        (*self.location.borrow()).expect("the router is mounted")
    }

    /// The current address (tracked).
    pub fn path(&self) -> String {
        self.location().get()
    }

    /// Opens `target` (`docs/03-adapters-and-pipeline.md` §1.1, 링크
    /// 활성화): an app address this client draws as a new history entry;
    /// one it does not draw as the target loads it (a new document on the
    /// web); anything outside the app as the target opens it (the browser
    /// on the web, the OS's browser for `http`/`https` on native).
    pub fn navigate(&self, target: &str) {
        let Some(h) = self.history.borrow().clone() else {
            self.location().set(target.to_owned());
            return;
        };
        match h.destination(target) {
            Destination::App(address) => {
                if !self.draws(&address) && h.load(&address) {
                    return;
                }
                h.push(&address);
                self.location().set(address);
            }
            Destination::Outside => h.open_outside(target),
        }
    }

    /// Whether this client draws `address` (`/projects/7?tab=a`): a route
    /// of the client matches its path, or the app's `.root(..)` screen
    /// stands for it. The not-found screen does not count.
    pub fn draws(&self, address: &str) -> bool {
        let path = address.split_once('?').map_or(address, |p| p.0);
        !matches!(self.resolve(path), Resolved::NotFound)
    }

    /// What draws `path`: the first route that matches it (with its
    /// parameters), the root screen, or nothing.
    fn resolve(&self, path: &str) -> Resolved<'_> {
        if let Some(found) = self
            .routes
            .iter()
            .find_map(|r| r.matches(path).map(|p| (r, p)))
        {
            return Resolved::Route(found.0, found.1);
        }
        match &self.root {
            Some(root) if path == "/" || self.routes.is_empty() => Resolved::Root(root),
            _ => Resolved::NotFound,
        }
    }

    /// Replaces the current entry with `path`.
    pub fn replace(&self, path: &str) {
        if let Some(h) = self.history.borrow().clone() {
            h.replace(path);
        }
        self.location().set(path.to_owned());
    }

    /// Goes back one entry.
    pub fn back(&self) {
        let h = self.history.borrow().clone();
        if let Some(p) = h.and_then(|h| h.back()) {
            self.location().set(p);
        }
    }

    /// The address changed outside the router (browser back/forward).
    pub fn set_location(&self, path: &str) {
        self.location().set(path.to_owned());
    }

    fn screen(self: &Rc<Self>, address: &str) -> Element {
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        let owner = (*self.owner.borrow()).expect("mounted");
        let resolved = if self.forced_not_found.get() {
            Resolved::NotFound
        } else {
            self.resolve(path)
        };
        let (render, scope, params): (Render, Scope, Vec<(String, String)>) = match resolved {
            Resolved::Route(r, params) => {
                for g in &r.guards {
                    match g {
                        Guard::RequireAuth { redirect } => {
                            let signed_in = self
                                .app_scope
                                .get::<AuthState>()
                                .is_some_and(|a| a.is_signed_in());
                            if !signed_in && path != redirect {
                                let me = self.clone();
                                let to = redirect.clone();
                                // Redirect after this evaluation finishes.
                                serge_core::spawn(async move { me.replace(&to) });
                                return Element::empty();
                            }
                        }
                    }
                }
                (r.render.clone(), r.feature.scope(owner), params)
            }
            Resolved::Root(root) => (root.clone(), self.app_scope.clone(), Vec::new()),
            Resolved::NotFound => match &self.not_found {
                Some(screen) => (screen.clone(), self.app_scope.clone(), Vec::new()),
                None => return message(NOT_FOUND.into()),
            },
        };
        let screen_scope = scope.child();
        screen_scope.provide(RouteParams {
            path: params,
            query: query.to_owned(),
        });
        Element::scoped(
            screen_scope,
            region(move || match render() {
                Ok(e) => e,
                Err(e) => message(format!("This address is not valid: {}", e.message())),
            }),
        )
    }
}

/// What serge draws for an address no route matches when the app has no
/// `.not_found(..)` screen.
pub const NOT_FOUND: &str = "Page not found";

/// A route as export v2 reads it ([`Assembled::route_info`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteInfo {
    /// The pattern (`/docs/{page}`).
    pub pattern: String,
    /// Whether a guard covers it.
    pub guarded: bool,
    /// How its pages are delivered.
    pub delivery: Delivery,
    /// The concrete paths the app lists for it, if it lists any.
    pub paths: Option<Vec<String>>,
}

enum Resolved<'a> {
    Route(&'a FlatRoute, Vec<(String, String)>),
    Root(&'a Render),
    NotFound,
}

fn message(text: String) -> Element {
    use serge_core::builder::{Build, Lit};
    use serge_core::widgets::Text;
    Text::__new().__text(Lit(text)).build()
}

/// An assembled app: its scope, title and router.
pub struct Assembled {
    /// The app scope (provided values, the transport).
    pub scope: Scope,
    /// The window or page title.
    pub title: String,
    /// The light and dark theme colors.
    pub palette: Palette,
    layout: Option<Layout>,
    router: Rc<Router>,
}

impl fmt::Debug for Assembled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Assembled")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl Assembled {
    /// UI routes in matching order, with whether they have client-side guards.
    pub fn routes(&self) -> impl Iterator<Item = (&str, bool)> {
        self.router
            .routes
            .iter()
            .map(|r| (r.pattern.source.as_str(), !r.guards.is_empty()))
    }
    /// Whether the app declares a root screen in addition to its named routes.
    pub fn has_root(&self) -> bool {
        self.router.root.is_some()
    }

    /// Whether the app declares its own not-found screen
    /// ([`SergeApp::not_found`] and the like).
    pub fn has_not_found(&self) -> bool {
        self.router.not_found_delivery.is_some()
    }

    /// How the app's not-found screen is delivered, if it declares one.
    pub fn not_found_delivery(&self) -> Option<Delivery> {
        self.router.not_found_delivery
    }

    /// The routes as export v2 needs them (`docs/03-adapters-and-pipeline.md`
    /// §3.3): pattern, guard, delivery and the paths the app lists (its
    /// `.paths(..)` run here). The root screen of an app stands for `/`
    /// when no route is `/`.
    pub fn route_info(&self) -> Vec<RouteInfo> {
        let mut out: Vec<RouteInfo> = self
            .router
            .routes
            .iter()
            .map(|r| RouteInfo {
                pattern: r.pattern.source.clone(),
                guarded: !r.guards.is_empty(),
                delivery: r.delivery,
                paths: r.listing.as_ref().map(|l| l()),
            })
            .collect();
        if self.has_root() && !out.iter().any(|r| r.pattern == "/") {
            out.push(RouteInfo {
                pattern: "/".into(),
                guarded: false,
                delivery: Delivery::Csr,
                paths: None,
            });
        }
        out
    }

    /// On the client: only `paths` match the route `pattern` (one with
    /// parameters, hydrated), as the build listed them
    /// (`docs/03-adapters-and-pipeline.md` §3.2). Other paths of the pattern
    /// are not found, and links to them load from the server. A route
    /// declared `csr` counts too: Cargo `ssg` paths make it hydrated.
    pub fn set_listed_paths(&self, pattern: &str, paths: impl IntoIterator<Item = String>) {
        if let Some(r) = self
            .router
            .routes
            .iter()
            .find(|r| r.pattern.source == pattern && r.delivery != Delivery::Static)
        {
            *r.listed.borrow_mut() = Some(
                paths
                    .into_iter()
                    .map(|p| normal_path(&p).to_owned())
                    .collect(),
            );
        }
    }

    /// Uses `history` from now on (like [`with_history`](Self::with_history),
    /// for an app already in hand: export renders each path with its own).
    pub fn set_history(&self, history: Rc<dyn History>) {
        *self.router.history.borrow_mut() = Some(history);
    }

    /// The app's element showing its not-found screen whatever the address
    /// (export renders `404.html` with it). The router keeps drawing
    /// not-found until the next [`element`](Self::element).
    pub fn not_found_element(&self) -> Element {
        let e = self.element();
        self.router.forced_not_found.set(true);
        e
    }

    /// The router.
    pub fn router(&self) -> Rc<Router> {
        self.router.clone()
    }

    /// Uses `history` instead of the in-memory default (the web target
    /// passes the browser's).
    pub fn with_history(self, history: Rc<dyn History>) -> Self {
        *self.router.history.borrow_mut() = Some(history);
        self
    }

    /// The app's element: the current screen. Call it inside the root view
    /// (the target's mount does); it installs the navigation hook.
    pub fn element(&self) -> Element {
        let r = self.router.clone();
        r.forced_not_found.set(false);
        *r.owner.borrow_mut() = Some(Owner::current());
        let existing = r.history.borrow().clone();
        let start = match existing {
            Some(h) => h.current(),
            None => {
                let h = Rc::new(MemoryHistory::new(&r.start));
                *r.history.borrow_mut() = Some(h);
                r.start.clone()
            }
        };
        *r.location.borrow_mut() = Some(signal(start));
        let nav = r.clone();
        serge_core::set_navigator(Rc::new(move |p| nav.navigate(p)));
        let check = r.clone();
        serge_core::set_route_check(Rc::new(move |a| check.draws(a)));
        BACK.with(|b| {
            let r2 = r.clone();
            *b.borrow_mut() = Some(Rc::new(move || r2.back()));
        });
        let loc = r.location();
        LOCATION.with(|l| l.set(Some(loc)));
        let screens = region(move || {
            let address = r.path();
            r.screen(&address)
        });
        match &self.layout {
            Some(layout) => layout(screens),
            None => screens,
        }
    }
}

thread_local! {
    static BACK: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static LOCATION: std::cell::Cell<Option<Signal<String>>> = const { std::cell::Cell::new(None) };
}

/// The current address (`/projects/7?tab=a`), tracked: a navigation bar
/// that reads it updates on navigation. `"/"` before the app is mounted.
pub fn location() -> String {
    LOCATION
        .with(|l| l.get())
        .map_or_else(|| "/".to_owned(), |s| s.get())
}

/// Goes back one screen.
pub fn back() {
    let f = BACK.with(|b| b.borrow().clone());
    if let Some(f) = f {
        f();
    }
}

/// Opens `path` in the app's router.
pub fn navigate(path: &str) {
    serge_core::navigate(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_and_decode() {
        let p = Pattern::parse("/projects/{id}").unwrap();
        assert_eq!(
            p.matches("/projects/7"),
            Some(vec![("id".into(), "7".into())])
        );
        assert_eq!(
            p.matches("/projects/a%20b"),
            Some(vec![("id".into(), "a b".into())])
        );
        assert_eq!(p.matches("/projects"), None);
        assert!(Pattern::parse("projects").is_err());
        assert!(Pattern::parse("/p/{a b}").is_err());
        assert!(Pattern::parse("/p/x{id}").is_err());
    }

    fn page() -> Element {
        Element::empty()
    }

    fn info(app: &Assembled) -> Vec<(String, Delivery, Option<Vec<String>>)> {
        app.route_info()
            .into_iter()
            .map(|r| (r.pattern, r.delivery, r.paths))
            .collect()
    }

    #[test]
    fn routes_carry_their_delivery_and_listing() {
        let app = SergeApp::new()
            .feature(
                feature()
                    .static_route("/", page)
                    .static_route("/docs/{page}", page)
                    .paths(|| ["/docs/a", "/docs/b"])
                    .hydrate_route("/search", page)
                    .route("/live/{id}", page),
            )
            .static_not_found(page)
            .assemble()
            .unwrap();
        let listed = Some(vec!["/docs/a".to_owned(), "/docs/b".to_owned()]);
        assert_eq!(
            info(&app),
            [
                ("/".to_owned(), Delivery::Static, None),
                ("/docs/{page}".to_owned(), Delivery::Static, listed),
                ("/search".to_owned(), Delivery::Hydrate, None),
                ("/live/{id}".to_owned(), Delivery::Csr, None),
            ]
        );
        assert_eq!(app.not_found_delivery(), Some(Delivery::Static));
        // A root screen stands for `/` when no route is `/`.
        let rooted = SergeApp::new().root(page).assemble().unwrap();
        assert_eq!(info(&rooted), [("/".to_owned(), Delivery::Csr, None)]);
    }

    #[test]
    fn a_listing_needs_a_prerendered_route_before_it() {
        let alone = SergeApp::new()
            .feature(feature().paths(|| ["/a"]).route("/a", page))
            .assemble()
            .unwrap_err();
        assert!(
            alone
                .0
                .iter()
                .any(|p| p.contains("needs a route before it")),
            "{alone}"
        );
        let csr = SergeApp::new()
            .feature(feature().route("/p/{id}", page).paths(|| ["/p/1"]))
            .assemble()
            .unwrap_err();
        assert!(csr.0.iter().any(|p| p.contains("/p/{id}")), "{csr}");
    }

    #[test]
    fn listed_paths_are_the_only_ones_a_hydrated_pattern_draws() {
        let app = SergeApp::new()
            .feature(
                feature()
                    .hydrate_route("/h/{id}", page)
                    // A csr route Cargo `ssg` made hydrated.
                    .route("/c/{id}", page)
                    .static_route("/s/{id}", page)
                    .paths(|| ["/s/1"]),
            )
            .assemble()
            .unwrap();
        let router = app.router();
        assert!(
            router.draws("/h/2") && router.draws("/c/2"),
            "every path before the build's list"
        );
        app.set_listed_paths("/h/{id}", ["/h/1".to_owned()]);
        app.set_listed_paths("/c/{id}", ["/c/1".to_owned()]);
        app.set_listed_paths("/s/{id}", ["/s/9".to_owned()]);
        assert!(router.draws("/h/1") && router.draws("/h/1/") && router.draws("/c/1"));
        assert!(!router.draws("/h/2") && !router.draws("/c/2"));
        // Not a client route: the list does not apply to a static one.
        assert!(router.draws("/s/2"));
    }
}

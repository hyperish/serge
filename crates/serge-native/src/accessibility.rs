//! The retained native view tree is also the source of platform semantics.
//! IDs follow node lifetimes, including keyed moves and arena slot reuse.
use super::{
    Ui,
    tree::{NKind, NNode, Tree},
};
use accesskit::{
    Action, ActionData, ActionRequest, Live, Node, Rect, Role, Toggled, TreeId, TreeInfo,
    TreeUpdate,
};
use serge_core::{Attr, CellHeader, Kind, Role as SergeRole};

/// The platform's name for a `role` property.
fn named(role: SergeRole) -> Role {
    match role {
        SergeRole::Main => Role::Main,
        SergeRole::Navigation => Role::Navigation,
        SergeRole::Banner => Role::Banner,
        SergeRole::ContentInfo => Role::ContentInfo,
        SergeRole::Complementary => Role::Complementary,
        SergeRole::Region => Role::Region,
        SergeRole::Article => Role::Article,
        SergeRole::List => Role::List,
        SergeRole::ListItem => Role::ListItem,
        SergeRole::Status => Role::Status,
        SergeRole::Alert => Role::Alert,
    }
}

/// The role of a node's kind, which also decides what it can do.
fn role(n: &NNode) -> Role {
    let kind = match n.kind {
        NKind::Root => return Role::Window,
        NKind::Group => return Role::GenericContainer,
        NKind::Text => return Role::Label,
        NKind::Widget(kind) => kind,
    };
    match kind {
        Kind::View | Kind::Stack | Kind::Card | Kind::SkipLink => Role::GenericContainer,
        Kind::Prose => Role::Document,
        Kind::Quote => Role::Blockquote,
        Kind::Rule => Role::Splitter,
        Kind::Break => Role::LineBreak,
        Kind::Text => Role::Label,
        Kind::Button => Role::Button,
        Kind::Link => Role::Link,
        Kind::Checkbox => Role::CheckBox,
        Kind::Input => Role::TextInput,
        Kind::ProgressBar => Role::ProgressIndicator,
        Kind::Slider => Role::Slider,
        Kind::Canvas => Role::Canvas,
        Kind::Heading => Role::Heading,
        // One text is read as text; a sentence of several pieces holds them.
        Kind::Paragraph if n.form.mixed => Role::Paragraph,
        Kind::Paragraph => Role::Label,
        _ if kind.is_inline() && n.form.mixed => Role::GenericContainer,
        Kind::Strong | Kind::Em | Kind::Code | Kind::Span | Kind::Strike => Role::Label,
        Kind::CodeBlock => Role::Code,
        Kind::List => Role::List,
        Kind::ListItem => Role::ListItem,
        Kind::Image => Role::Image,
        Kind::Table => Role::Table,
        Kind::TableHead | Kind::TableBody => Role::RowGroup,
        Kind::TableRow => Role::Row,
        Kind::TableCell => match n.form.header {
            Some(CellHeader::Column) => Role::ColumnHeader,
            Some(CellHeader::Row) => Role::RowHeader,
            None => Role::Cell,
        },
        Kind::Disclosure => Role::DisclosureTriangle,
    }
}

/// The nodes under `id` a screen reader reaches: not what a closed
/// disclosure hides, nor the pieces of a link or heading, which its own
/// name already has (a heading keeps its links).
fn exposed(tree: &Tree, id: usize) -> Vec<usize> {
    let Some(n) = tree.node(id) else {
        return Vec::new();
    };
    match n.kind {
        _ if n.closed() => Vec::new(),
        NKind::Widget(Kind::Link) => Vec::new(),
        NKind::Widget(Kind::Heading) => {
            let mut links = Vec::new();
            tree.walk(id, &mut |id, n| {
                if n.kind == NKind::Widget(Kind::Link) {
                    links.push(id);
                }
            });
            links
        }
        _ => n.children.clone(),
    }
}

impl Ui {
    /// Describes the current native tree and keyboard focus. Bounds are in
    /// window pixels at the supplied scale, matching the last layout.
    pub fn accessibility_tree(&self, title: &str, scale: f64) -> TreeUpdate {
        let tree = self.shared.tree.borrow();
        let root = tree.node(tree.root).expect("root").access_id;
        let mut nodes = Vec::new();
        let mut queue = vec![tree.root];
        while let Some(id) = queue.pop() {
            let Some(n) = tree.node(id) else { continue };
            let role = role(n);
            let children = exposed(&tree, id);
            queue.extend(children.iter().rev());
            let mut node = Node::new(n.form.role.map_or(role, named));
            if let Some(slot) = &n.viewport {
                if slot.unavailable() {
                    node.set_label(format!("{} (viewport unavailable)", slot.label()));
                } else {
                    node.set_label(slot.label());
                }
            }
            for child in children.iter().filter_map(|id| tree.node(*id)) {
                node.push_child(child.access_id);
            }
            let b = n.rect;
            let y = if n.kind == NKind::Root {
                b.y
            } else {
                b.y - tree.scroll_y
            };
            node.set_bounds(Rect {
                x0: f64::from(b.x) * scale,
                y0: f64::from(y) * scale,
                x1: f64::from(b.right()) * scale,
                y1: f64::from(y + b.height) * scale,
            });
            if n.kind == NKind::Root {
                node.set_label(title);
            }
            // A container of several pieces is read piece by piece.
            let pieces =
                n.form.mixed && !matches!(n.kind, NKind::Widget(Kind::Heading | Kind::Link));
            if !n.text().is_empty() && !pieces {
                if role == Role::Label {
                    node.set_value(n.text());
                } else {
                    node.set_label(n.text());
                }
            }
            if n.kind == NKind::Widget(Kind::Heading) {
                node.set_level(usize::from(n.form.level));
            }
            if let Some(alt) = n.attr(Attr::Alt) {
                if alt.as_str().is_empty() {
                    node.set_hidden();
                } else {
                    node.set_label(alt.as_str());
                }
            }
            if let Some(label) = n.attr(Attr::Label).map(|v| v.as_str())
                && !label.is_empty()
            {
                node.set_label(label);
            }
            match n.form.role {
                Some(SergeRole::Status) => node.set_live(Live::Polite),
                Some(SergeRole::Alert) => node.set_live(Live::Assertive),
                _ => {}
            }
            if let Some(p) = n.attr(Attr::Placeholder) {
                node.set_placeholder(p.as_str());
            }
            let disabled = n.flag(Attr::Disabled);
            if disabled {
                node.set_disabled();
            }
            if n.focusable() {
                node.add_action(Action::Focus);
            }
            match role {
                Role::Button | Role::Link | Role::CheckBox => {
                    if !disabled {
                        node.add_action(Action::Click);
                    }
                    if role == Role::CheckBox {
                        node.set_toggled(if n.flag(Attr::Checked) {
                            Toggled::True
                        } else {
                            Toggled::False
                        });
                    }
                    if let Some(href) = n.attr(Attr::Href) {
                        node.set_url(href.as_str());
                    }
                }
                Role::DisclosureTriangle => {
                    let open = n.flag(Attr::Open);
                    node.set_expanded(open);
                    node.add_action(Action::Click);
                    node.add_action(if open {
                        Action::Collapse
                    } else {
                        Action::Expand
                    });
                }
                Role::TextInput => {
                    node.set_value(n.input.as_str());
                    if !disabled {
                        node.add_action(Action::SetValue);
                    }
                }
                Role::Slider | Role::ProgressIndicator => {
                    node.set_numeric_value(f64::from(n.num(Attr::Value, 0.0)));
                    node.set_min_numeric_value(f64::from(n.num(Attr::Min, 0.0)));
                    node.set_max_numeric_value(f64::from(n.num(Attr::Max, 1.0)));
                    if role == Role::Slider && !disabled {
                        let step = n.num(Attr::Step, 0.0);
                        if step > 0.0 {
                            node.set_numeric_value_step(f64::from(step));
                        }
                        node.add_action(Action::SetValue);
                        node.add_action(Action::Increment);
                        node.add_action(Action::Decrement);
                    }
                }
                _ => {}
            }
            nodes.push((n.access_id, node));
        }
        let focus = tree
            .focus
            .and_then(|id| tree.node(id))
            .map_or(root, |n| n.access_id);
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(root)),
            tree_id: TreeId::ROOT,
            focus,
        }
    }

    /// Applies a platform action to a live enabled widget using its normal
    /// view scope and input handlers. Late requests for unmounted nodes expire.
    pub fn accessibility_action(&self, request: ActionRequest) {
        if request.target_tree != TreeId::ROOT {
            return;
        }
        let tree = self.shared.tree.borrow();
        let Some((id, n)) = tree
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(id, n)| Some((id, n.as_ref()?)))
            .find(|(_, n)| n.access_id == request.target_node)
        else {
            return;
        };
        if n.flag(Attr::Disabled) {
            return;
        }
        let NKind::Widget(kind) = n.kind else {
            return;
        };
        match (request.action, kind, request.data) {
            (
                Action::Focus,
                Kind::Button
                | Kind::Link
                | Kind::Checkbox
                | Kind::Input
                | Kind::Slider
                | Kind::Disclosure,
                _,
            ) => {
                drop(tree);
                self.shared.tree.borrow_mut().focus = Some(id);
                self.shared.changed();
            }
            (Action::Click, Kind::Button | Kind::Link | Kind::Checkbox | Kind::Disclosure, _) => {
                drop(tree);
                self.activate(id);
            }
            (Action::Expand | Action::Collapse, Kind::Disclosure, _) => {
                let open = n.flag(Attr::Open);
                drop(tree);
                if open != (request.action == Action::Expand) {
                    self.activate(id);
                }
            }
            (Action::SetValue, Kind::Input, Some(ActionData::Value(value))) => {
                drop(tree);
                self.shared.tree.borrow_mut().focus = Some(id);
                self.edit(|s| *s = value.chars().filter(|c| !c.is_control()).collect());
            }
            (action, Kind::Slider, data) => {
                drop(tree);
                match (action, data) {
                    (Action::SetValue, Some(ActionData::NumericValue(v))) => {
                        self.set_slider(id, |_, _| v as f32)
                    }
                    (Action::Increment | Action::Decrement, _) => self.set_slider(id, |n, step| {
                        n.num(Attr::Value, n.num(Attr::Min, 0.0))
                            + if action == Action::Increment {
                                step
                            } else {
                                -step
                            }
                    }),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

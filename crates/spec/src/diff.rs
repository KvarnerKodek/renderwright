use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use serde_json::Value;

use crate::model::{Node, Props, Scalar, Screen, Spec};
use crate::tokens::{Deprecated, TokenGroup, TokenNode, resolve};

const NONE: &str = "(none)";

/// A named part of a spec: its fields, and its parts keyed by the path suffix that names them.
#[derive(Default)]
struct Entity {
    fields: IndexMap<String, String>,
    children: IndexMap<String, Entity>,
}

/// Every difference between two specs, one line each, as `path: old -> new`, `path: added` or
/// `path: removed`. Nodes are compared with their props resolved, matched by id within a screen.
pub fn diff(old: &Spec, new: &Spec) -> Vec<String> {
    let mut out = Vec::new();
    entity(&mut out, "", &spec_entity(old), &spec_entity(new));
    for (name, screen) in &new.screens {
        match old.screens.get(name) {
            Some(was) => Screens {
                old,
                new,
                out: &mut out,
            }
            .screen(name, was, screen),
            None => out.push(format!("{name}: added")),
        }
    }
    for name in old.screens.keys().filter(|n| !new.screens.contains_key(*n)) {
        out.push(format!("{name}: removed"));
    }
    for (name, component) in &new.components {
        if let Some(was) = old.components.get(name) {
            let path = format!("component/{name}");
            Screens {
                old,
                new,
                out: &mut out,
            }
            .body(
                &path,
                &format!("{path}.children"),
                &was.children,
                &component.children,
            );
        }
    }
    out
}

/// A node's children as written, or none when its component holds itself; a `select` is a field of its node.
fn rendered<'a>(spec: &'a Spec, node: &'a Node) -> &'a [Node] {
    if node.children.is_empty() && crate::validate::holds_itself(spec, &node.component).is_some() {
        return &[];
    }
    spec.listed(node)
}

fn entity(out: &mut Vec<String>, path: &str, old: &Entity, new: &Entity) {
    fields(out, path, &old.fields, &new.fields);
    for (key, child) in &new.children {
        match old.children.get(key) {
            Some(was) => entity(out, &format!("{path}{key}"), was, child),
            None => out.push(format!("{path}{key}: added")),
        }
    }
    for key in old
        .children
        .keys()
        .filter(|k| !new.children.contains_key(*k))
    {
        out.push(format!("{path}{key}: removed"));
    }
}

fn fields(
    out: &mut Vec<String>,
    path: &str,
    old: &IndexMap<String, String>,
    new: &IndexMap<String, String>,
) {
    let keys = new
        .keys()
        .chain(old.keys().filter(|k| !new.contains_key(*k)));
    for key in keys {
        let (was, is) = (old.get(key), new.get(key));
        if was != is {
            let at = match (path, key.as_str()) {
                (p, "") => p.to_owned(),
                ("", k) => k.to_owned(),
                (p, k) => format!("{p}.{k}"),
            };
            let show = |v: Option<&String>| v.map_or(NONE, String::as_str).to_owned();
            out.push(format!("{at}: {} -> {}", show(was), show(is)));
        }
    }
}

fn spec_entity(spec: &Spec) -> Entity {
    let mut root = Entity::default();
    root.fields.insert("name".into(), spec.name.clone());
    if let Some(page) = &spec.page {
        root.fields.insert("page".into(), page.clone());
    }
    for (name, bp) in &spec.breakpoints {
        let mut e = Entity::default();
        e.fields.insert("width".into(), bp.width.to_string());
        e.fields.insert("height".into(), bp.height.to_string());
        root.children.insert(format!("breakpoint/{name}"), e);
    }
    for name in spec.themes.keys() {
        let theme = spec.theme(name).expect("a listed theme");
        root.children
            .insert(format!("theme/{name}"), group(&theme, &theme, "", "/"));
    }
    for (name, c) in &spec.components {
        let mut e = Entity::default();
        e.fields.insert("primitive".into(), c.primitive.clone());
        if let Some(mantine) = &c.mantine {
            let json = serde_json::to_string(mantine).expect("serialisable");
            e.fields.insert("mantine".into(), json);
        }
        e.fields.extend(props(&c.props));
        for (kind, layers) in [
            ("variants", &c.variants),
            ("states", &c.states),
            ("at", &c.at),
        ] {
            for (layer, p) in layers {
                let fields = props(p).collect();
                let child = Entity {
                    fields,
                    children: IndexMap::new(),
                };
                e.children.insert(format!(".{kind}.{layer}"), child);
            }
        }
        for (variant, states) in &c.variant_states {
            for (state, p) in states {
                let child = Entity {
                    fields: props(p).collect(),
                    children: IndexMap::new(),
                };
                e.children
                    .insert(format!(".variant_states.{variant}.{state}"), child);
            }
        }
        root.children.insert(format!("component/{name}"), e);
    }
    root
}

fn group(root: &TokenGroup, g: &TokenGroup, path: &str, sep: &str) -> Entity {
    let mut e = Entity::default();
    let kind = g.kind.map(|k| k.to_string());
    meta(
        &mut e.fields,
        kind,
        &g.description,
        &g.deprecated,
        &g.extensions,
    );
    for (key, node) in &g.children {
        let at = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        let child = match node {
            TokenNode::Group(child) => group(root, child, &at, "."),
            TokenNode::Token(t) => {
                let mut e = Entity::default();
                leaves(&mut e.fields, "", &t.value);
                let kind = resolve(root, &at).ok().map(|k| k.to_string());
                meta(
                    &mut e.fields,
                    kind,
                    &t.description,
                    &t.deprecated,
                    &t.extensions,
                );
                e
            }
        };
        e.children.insert(format!("{sep}{key}"), child);
    }
    e
}

fn meta(
    out: &mut IndexMap<String, String>,
    kind: Option<String>,
    description: &Option<String>,
    deprecated: &Option<Deprecated>,
    extensions: &Option<Value>,
) {
    let deprecated = deprecated.as_ref().map(|d| match d {
        Deprecated::Flag(b) => b.to_string(),
        Deprecated::Reason(r) => quote(r),
    });
    [
        ("$type", kind),
        ("$description", description.as_deref().map(quote)),
        ("$deprecated", deprecated),
    ]
    .into_iter()
    .for_each(|(k, v)| out.extend(v.map(|v| (k.to_owned(), v))));
    if let Some(extensions) = extensions {
        leaves(out, "$extensions", extensions);
    }
}

fn props(p: &Props) -> impl Iterator<Item = (String, String)> + '_ {
    p.iter().map(|(k, v)| (format!("props.{k}"), scalar(v)))
}

fn scalar(v: &Scalar) -> String {
    match v {
        Scalar::Bool(b) => b.to_string(),
        Scalar::Int(i) => i.to_string(),
        Scalar::Float(f) => f.to_string(),
        Scalar::Str(s) => s.clone(),
    }
}

/// A JSON value's leaves by field path, so objects compare without regard to key order.
fn leaves(out: &mut IndexMap<String, String>, path: &str, v: &Value) {
    let at = |k: &str| {
        if path.is_empty() {
            k.to_owned()
        } else {
            format!("{path}.{k}")
        }
    };
    match v {
        Value::Object(m) if !m.is_empty() => m.iter().for_each(|(k, v)| leaves(out, &at(k), v)),
        Value::Array(a) if !a.is_empty() => a
            .iter()
            .enumerate()
            .for_each(|(i, v)| leaves(out, &at(&i.to_string()), v)),
        v => {
            out.insert(path.to_owned(), json(v));
        }
    }
}

fn json(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

fn quote(s: &str) -> String {
    Value::from(s).to_string()
}

/// A node's name in a line: `component#id`, or `component[n]` for the n-th id-less sibling of that component.
fn label(node: &Node, n: usize) -> String {
    match &node.id {
        Some(id) => format!("{}#{id}", node.component),
        None => format!("{}[{n}]", node.component),
    }
}

/// A node's name as an ancestor in a path: its id, else its label.
fn segment(node: &Node, n: usize) -> String {
    node.id.clone().unwrap_or_else(|| label(node, n))
}

/// Each node with its index among the id-less siblings of its component.
fn numbered(nodes: &[Node]) -> Vec<(&Node, usize)> {
    let mut seen = HashMap::<&str, usize>::new();
    nodes
        .iter()
        .map(|node| match node.id {
            Some(_) => (node, 0),
            None => {
                let count = seen.entry(&node.component).or_default();
                *count += 1;
                (node, *count - 1)
            }
        })
        .collect()
}

type Parent = Option<*const Node>;

struct Placed<'a> {
    node: &'a Node,
    parent: Parent,
    path: String,
}

struct Screens<'a> {
    old: &'a Spec,
    new: &'a Spec,
    out: &'a mut Vec<String>,
}

impl<'a> Screens<'a> {
    fn screen(&mut self, name: &str, old: &'a Screen, new: &'a Screen) {
        let title = |s: &Screen| IndexMap::from([("title".to_owned(), quote(&s.title))]);
        fields(self.out, name, &title(old), &title(new));
        self.body(name, &format!("{name}.body"), &old.body, &new.body);
    }

    fn body(&mut self, path: &str, list: &str, old: &'a [Node], new: &'a [Node]) {
        let mut ids = HashMap::new();
        index(self.old, old, None, path, &mut ids);
        let mut matched = HashSet::new();
        self.nodes(new, Some((old, None)), path, list, &ids, &mut matched);
        self.removed(old, path, &matched);
    }

    /// Walks `nodes` against `old`, the old children of their parent's counterpart and that
    /// counterpart, if the parent has one.
    fn nodes(
        &mut self,
        nodes: &'a [Node],
        old: Option<(&'a [Node], Parent)>,
        path: &str,
        list: &str,
        ids: &HashMap<&str, Placed<'a>>,
        matched: &mut HashSet<*const Node>,
    ) {
        let unnamed: HashMap<(&str, usize), &Node> = old
            .map(|(o, _)| numbered(o))
            .unwrap_or_default()
            .into_iter()
            .filter(|(node, _)| node.id.is_none())
            .map(|(node, n)| ((node.component.as_str(), n), node))
            .collect();
        let mut order = Vec::new();
        for (node, n) in numbered(nodes) {
            let at = format!("{path}/{}", label(node, n));
            let was = match &node.id {
                Some(id) => ids.get(id.as_str()).map(|p| {
                    match old {
                        Some((_, parent)) if parent == p.parent => {}
                        _ => self.out.push(format!("{at}: moved from {}", p.path)),
                    }
                    p.node
                }),
                None => unnamed.get(&(node.component.as_str(), n)).copied(),
            };
            let inner = format!("{path}/{}", segment(node, n));
            match was {
                Some(was) => {
                    matched.insert(was as *const Node);
                    if let Some((list, _)) = old
                        && let Some(i) = list.iter().position(|o| std::ptr::eq(o, was))
                    {
                        order.push((i, segment(node, n)));
                    }
                    let (before, after) = (node_fields(self.old, was), node_fields(self.new, node));
                    fields(self.out, &at, &before, &after);
                    let below = Some((rendered(self.old, was), Some(was as *const Node)));
                    self.nodes(
                        rendered(self.new, node),
                        below,
                        &inner,
                        &format!("{inner}.children"),
                        ids,
                        matched,
                    );
                }
                None => {
                    if old.is_some() {
                        self.out.push(format!("{at}: added"));
                    }
                    self.nodes(rendered(self.new, node), None, &inner, "", ids, matched);
                }
            }
        }
        if order.windows(2).any(|w| w[0].0 > w[1].0) {
            let is = order.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>();
            order.sort_by_key(|(i, _)| *i);
            let was: Vec<_> = order.iter().map(|(_, s)| s.as_str()).collect();
            self.out
                .push(format!("{list}: {} -> {}", was.join(", "), is.join(", ")));
        }
    }

    fn removed(&mut self, nodes: &[Node], path: &str, matched: &HashSet<*const Node>) {
        for (node, n) in numbered(nodes) {
            if matched.contains(&(node as *const Node)) {
                self.removed(
                    rendered(self.old, node),
                    &format!("{path}/{}", segment(node, n)),
                    matched,
                );
            } else {
                self.out.push(format!("{path}/{}: removed", label(node, n)));
            }
        }
    }
}

fn node_fields(spec: &Spec, node: &Node) -> IndexMap<String, String> {
    let mut f = IndexMap::new();
    f.insert("component".into(), node.component.clone());
    f.extend(node.variant.clone().map(|v| ("variant".into(), v)));
    f.extend(node.state.clone().map(|s| ("state".into(), s)));
    f.extend(node.text.as_deref().map(|t| ("text".into(), quote(t))));
    f.extend(node.select.clone().map(|s| ("select".into(), s)));
    f.extend(props(&spec.props(node)));
    for (breakpoint, p) in &node.at {
        f.extend(props(p).map(|(k, v)| (format!("at.{breakpoint}.{k}"), v)));
    }
    f
}

fn index<'a>(
    spec: &'a Spec,
    nodes: &'a [Node],
    parent: Parent,
    path: &str,
    ids: &mut HashMap<&'a str, Placed<'a>>,
) {
    for (node, n) in numbered(nodes) {
        if let Some(id) = &node.id {
            ids.insert(
                id,
                Placed {
                    node,
                    parent,
                    path: path.to_owned(),
                },
            );
        }
        index(
            spec,
            rendered(spec, node),
            Some(node as *const Node),
            &format!("{path}/{}", segment(node, n)),
            ids,
        );
    }
}

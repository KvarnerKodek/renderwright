use indexmap::IndexMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, de};

use crate::tokens::TokenGroup;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub breakpoints: IndexMap<String, Breakpoint>,
    pub themes: IndexMap<String, TokenGroup>,
    /// The component whose props style the page surface of every render.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    pub components: IndexMap<String, Component>,
    pub screens: IndexMap<String, Screen>,
    /// The files under `assets/`, by path from the spec directory; not part of its JSON form.
    #[serde(skip)]
    pub assets: IndexMap<String, Vec<u8>>,
}

impl Spec {
    /// A node's props as rendered: component props, then its variant's, its state's and its own.
    pub fn props(&self, node: &Node) -> Props {
        let mut props = Props::new();
        if let Some(component) = self.components.get(&node.component) {
            props.extend(component.props.clone());
            let choices = [
                (&node.variant, &component.variants),
                (&node.state, &component.states),
            ];
            for (choice, options) in choices {
                if let Some(layer) = choice.as_ref().and_then(|c| options.get(c)) {
                    props.extend(layer.clone());
                }
            }
            if let (Some(v), Some(s)) = (&node.variant, &node.state)
                && let Some(layer) = component.variant_states.get(v).and_then(|l| l.get(s))
            {
                props.extend(layer.clone());
            }
        }
        props.extend(node.props.clone());
        props
    }

    /// A node's children as rendered: its own, else its component's.
    pub fn children<'a>(&'a self, node: &'a Node) -> &'a [Node] {
        match self.components.get(&node.component) {
            Some(component) if node.children.is_empty() => &component.children,
            _ => &node.children,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub breakpoints: IndexMap<String, Breakpoint>,
    pub themes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    pub components: Vec<String>,
    pub screens: Vec<String>,
}

impl From<&Spec> for Manifest {
    fn from(spec: &Spec) -> Self {
        Manifest {
            name: spec.name.clone(),
            breakpoints: spec.breakpoints.clone(),
            themes: spec.themes.keys().cloned().collect(),
            page: spec.page.clone(),
            components: spec.components.keys().cloned().collect(),
            screens: spec.screens.keys().cloned().collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Breakpoint {
    pub width: u32,
    pub height: u32,
    /// A page of paper: PDFs take this size and content below its height is an issue.
    #[serde(default, skip_serializing_if = "is_false")]
    pub paper: bool,
    /// A page that reflows to the window, so its HTML declares the device width.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fluid: bool,
}

fn is_false(b: &bool) -> bool {
    !b
}

pub const PRIMITIVES: &[&str] = &[
    "stack", "grid", "text", "heading", "button", "link", "input", "card", "media", "nav", "badge",
    "table", "row", "cell", "list", "item", "figure", "inline", "strong", "code", "pre", "details",
    "tabs", "panel", "tablist", "sub",
];

/// Primitives that hold no children.
pub const VOID_PRIMITIVES: &[&str] = &["input", "figure"];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = Scalar;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a boolean, number or string")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Scalar, E> {
                Ok(Scalar::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Scalar, E> {
                Ok(Scalar::Int(v))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Scalar, E> {
                Ok(i64::try_from(v).map_or(Scalar::Float(v as f64), Scalar::Int))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Scalar, E> {
                Ok(Scalar::Float(v))
            }
            fn visit_str<E>(self, v: &str) -> Result<Scalar, E> {
                Ok(Scalar::Str(v.to_owned()))
            }
            fn visit_string<E>(self, v: String) -> Result<Scalar, E> {
                Ok(Scalar::Str(v))
            }
        }
        d.deserialize_any(Visitor)
    }
}

pub type Props = IndexMap<String, Scalar>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub primitive: String,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub props: Props,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub variants: IndexMap<String, Props>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub states: IndexMap<String, Props>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub variant_states: IndexMap<String, IndexMap<String, Props>>,
    /// What a node of this component holds when it lists no children of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub title: String,
    pub body: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub component: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub props: Props,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

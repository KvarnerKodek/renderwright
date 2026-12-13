use indexmap::IndexMap;
use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, de};

use crate::tokens::{TokenGroup, layer};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub breakpoints: IndexMap<String, Breakpoint>,
    /// Tokens every theme inherits; each theme's own file holds only what it overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Base>,
    pub themes: IndexMap<String, TokenGroup>,
    /// The component whose props style the page surface of every render.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    pub components: IndexMap<String, Component>,
    pub screens: IndexMap<String, Screen>,
}

impl Spec {
    /// A theme's tokens as validated and rendered: the base's, overlaid by the theme's own.
    pub fn theme(&self, name: &str) -> Option<Cow<'_, TokenGroup>> {
        let own = self.themes.get(name)?;
        Some(match &self.base {
            Some(base) => Cow::Owned(layer(&base.tokens, own, "", &mut vec![])),
            None => Cow::Borrowed(own),
        })
    }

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

    /// A node's children as rendered: its own, else its component's, with the child its
    /// `select` names given the `active` variant.
    pub fn children<'a>(&'a self, node: &'a Node) -> Cow<'a, [Node]> {
        let listed = self.listed(node);
        let Some(select) = node.select.as_ref().filter(|_| node.children.is_empty()) else {
            return Cow::Borrowed(listed);
        };
        let mut children = listed.to_vec();
        for child in &mut children {
            if child.id.as_ref() == Some(select) {
                child.variant = Some(ACTIVE.to_owned());
            }
        }
        Cow::Owned(children)
    }

    /// A node's children as written: its own, else its component's, before any `select`.
    pub(crate) fn listed<'a>(&'a self, node: &'a Node) -> &'a [Node] {
        match self.components.get(&node.component) {
            Some(component) if node.children.is_empty() => &component.children,
            _ => &node.children,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Base {
    pub name: String,
    pub tokens: TokenGroup,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub breakpoints: IndexMap<String, Breakpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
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
            base: spec.base.as_ref().map(|b| b.name.clone()),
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
}

pub const PRIMITIVES: &[&str] = &[
    "stack", "grid", "text", "heading", "button", "link", "input", "card", "media", "nav", "badge",
    "table", "row", "cell", "tabs", "tab", "code", "icon", "select", "checkbox", "switch",
    "textarea", "modal", "progress",
];

/// The variant a node's `select` gives the child it names.
pub const ACTIVE: &str = "active";

/// Primitives that hold no children.
pub const VOID_PRIMITIVES: &[&str] = &[
    "input", "code", "icon", "select", "checkbox", "switch", "textarea", "progress",
];

/// Primitives that hold only one primitive, which lives only inside them: `(parent, child)`.
pub const NESTED_PRIMITIVES: &[(&str, &str)] =
    &[("table", "row"), ("row", "cell"), ("tabs", "tab")];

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
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Scalar, E> {
                if !v.is_finite() {
                    return Err(E::custom("expected a finite number"));
                }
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
    /// Props that replace these within one breakpoint's width band.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub at: IndexMap<String, Props>,
    /// What a node of this component holds when it lists no children of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    /// The Mantine component this one styles, for generated themes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mantine: Option<Mantine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Mantine {
    pub component: String,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub default_props: IndexMap<String, serde_json::Value>,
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
    /// The id of the component's child that takes the `active` variant, when the node lists
    /// no children of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub props: Props,
    /// Props that replace these within one breakpoint's width band.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub at: IndexMap<String, Props>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

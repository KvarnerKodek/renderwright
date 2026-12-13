use indexmap::IndexMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, de};

use crate::tokens::TokenGroup;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    /// The base specs this one inherits from, as written in the manifest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extends: Vec<String>,
    /// The names this spec replaces in its bases.
    #[serde(default, skip_serializing_if = "Overrides::is_empty")]
    pub overrides: Overrides,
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
    /// The JSON files under `fixtures/`, by path from the spec directory; not part of its JSON form.
    #[serde(skip)]
    pub fixtures: IndexMap<String, serde_json::Value>,
    /// The texts of `strings/<locale>.yaml`, by locale; not part of its JSON form.
    #[serde(skip)]
    pub strings: IndexMap<String, serde_json::Value>,
    /// The locale a render reads `{{t.key}}` from; not part of its JSON form.
    #[serde(skip)]
    pub locale: Option<String>,
    /// What the spec inherits and does not define itself, and its own theme files.
    #[serde(
        default,
        rename = "inherited",
        skip_serializing_if = "Origin::is_empty"
    )]
    pub origin: Origin,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overrides {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breakpoints: Vec<String>,
}

impl Overrides {
    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.screens.is_empty() && self.breakpoints.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breakpoints: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixtures: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strings: Vec<String>,
    /// The token files of the spec itself, which merge over the themes of its bases.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub themes: IndexMap<String, TokenGroup>,
}

impl Origin {
    pub fn is_empty(&self) -> bool {
        *self == Origin::default()
    }
}

impl Spec {
    /// The locale a render reads texts from: the chosen one, else the first the spec has strings for.
    pub fn active_locale(&self) -> Option<&str> {
        self.locale
            .as_deref()
            .filter(|l| self.strings.contains_key(*l))
            .or_else(|| self.strings.keys().next().map(String::as_str))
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extends: Vec<String>,
    #[serde(default, skip_serializing_if = "Overrides::is_empty")]
    pub overrides: Overrides,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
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
            extends: spec.extends.clone(),
            overrides: spec.overrides.clone(),
            breakpoints: spec
                .breakpoints
                .iter()
                .filter(|(k, _)| !spec.origin.breakpoints.contains(k))
                .map(|(k, v)| (k.clone(), *v))
                .collect(),
            themes: if spec.extends.is_empty() {
                spec.themes.keys().cloned().collect()
            } else {
                spec.origin.themes.keys().cloned().collect()
            },
            page: spec.page.clone(),
            components: names_not_in(&spec.components, &spec.origin.components),
            screens: names_not_in(&spec.screens, &spec.origin.screens),
        }
    }
}

pub(crate) fn names_not_in<T>(all: &IndexMap<String, T>, skip: &[String]) -> Vec<String> {
    all.keys().filter(|k| !skip.contains(k)).cloned().collect()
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
    "tabs", "panel", "tablist", "sub", "shell", "chart", "slot", "reveal",
];

/// Primitives that hold no children.
pub const VOID_PRIMITIVES: &[&str] = &["input", "figure", "chart", "slot"];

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
    /// Props that replace the component's own up to a viewport width, keyed `max-width:<px>`.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub at: IndexMap<String, Props>,
    /// What a node of this component holds when it lists no children of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub title: String,
    /// Names of the values `navigate` gives this screen, read as `{{param.name}}`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub data: IndexMap<String, Source>,
    /// How many sheets of a paper breakpoint the screen prints on.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub pages: u32,
    pub body: Vec<Node>,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

/// A GET the app makes for a screen and the JSON file that stands in for its answer when rendering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub get: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigate: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub params: Props,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<Post>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<bool>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub set: Props,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Post {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub component: String,
    /// A path to an array: the node, or for a container its children, repeats once per element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<String>,
    #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
    pub bind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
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

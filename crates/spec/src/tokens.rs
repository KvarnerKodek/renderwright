use std::collections::HashSet;
use std::fmt;

use indexmap::IndexMap;
use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::diagnostic::{describe, expected, join};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenType {
    Color,
    Dimension,
    FontFamily,
    FontWeight,
    Duration,
    CubicBezier,
    Number,
    StrokeStyle,
    Border,
    Transition,
    Shadow,
    Gradient,
    Typography,
}

impl fmt::Display for TokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TokenType::Color => "color",
            TokenType::Dimension => "dimension",
            TokenType::FontFamily => "fontFamily",
            TokenType::FontWeight => "fontWeight",
            TokenType::Duration => "duration",
            TokenType::CubicBezier => "cubicBezier",
            TokenType::Number => "number",
            TokenType::StrokeStyle => "strokeStyle",
            TokenType::Border => "border",
            TokenType::Transition => "transition",
            TokenType::Shadow => "shadow",
            TokenType::Gradient => "gradient",
            TokenType::Typography => "typography",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Deprecated {
    Flag(bool),
    Reason(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TokenGroup {
    pub kind: Option<TokenType>,
    pub description: Option<String>,
    pub deprecated: Option<Deprecated>,
    pub extensions: Option<Value>,
    pub children: IndexMap<String, TokenNode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: Option<TokenType>,
    pub value: Value,
    pub description: Option<String>,
    pub deprecated: Option<Deprecated>,
    pub extensions: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenNode {
    Token(Token),
    Group(TokenGroup),
}

impl Serialize for TokenGroup {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(None)?;
        if let Some(kind) = &self.kind {
            map.serialize_entry("$type", kind)?;
        }
        if let Some(description) = &self.description {
            map.serialize_entry("$description", description)?;
        }
        if let Some(deprecated) = &self.deprecated {
            map.serialize_entry("$deprecated", deprecated)?;
        }
        if let Some(extensions) = &self.extensions {
            map.serialize_entry("$extensions", extensions)?;
        }
        for (name, node) in &self.children {
            map.serialize_entry(name, node)?;
        }
        map.end()
    }
}

impl Serialize for TokenNode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            TokenNode::Group(group) => group.serialize(s),
            TokenNode::Token(token) => {
                let mut map = s.serialize_map(None)?;
                if let Some(kind) = &token.kind {
                    map.serialize_entry("$type", kind)?;
                }
                map.serialize_entry("$value", &token.value)?;
                if let Some(description) = &token.description {
                    map.serialize_entry("$description", description)?;
                }
                if let Some(deprecated) = &token.deprecated {
                    map.serialize_entry("$deprecated", deprecated)?;
                }
                if let Some(extensions) = &token.extensions {
                    map.serialize_entry("$extensions", extensions)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for TokenGroup {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        group_from("", Map::deserialize(d)?)
            .map_err(|(path, message)| D::Error::custom(format!("{path}: {message}")))
    }
}

pub(crate) type Failure = (String, String);

pub(crate) fn group_from_value(value: Value) -> Result<TokenGroup, Failure> {
    match value {
        Value::Object(map) => group_from("", map),
        other => Err((
            String::new(),
            expected("a token group object", describe(&other)),
        )),
    }
}

fn node_from(path: &str, map: Map<String, Value>) -> Result<TokenNode, Failure> {
    if map.contains_key("$value") {
        token_from(path, map).map(TokenNode::Token)
    } else {
        group_from(path, map).map(TokenNode::Group)
    }
}

fn token_from(path: &str, map: Map<String, Value>) -> Result<Token, Failure> {
    let mut token = Token {
        kind: None,
        value: Value::Null,
        description: None,
        deprecated: None,
        extensions: None,
    };
    for (key, value) in map {
        let at = join(path, &key);
        match key.as_str() {
            "$type" => token.kind = Some(kind_from(at, value)?),
            "$value" => token.value = value,
            "$description" => token.description = Some(string_from(at, value)?),
            "$deprecated" => token.deprecated = Some(deprecated_from(at, value)?),
            "$extensions" => token.extensions = Some(value),
            _ => {
                return Err((
                    at,
                    expected(
                        "$type, $value, $description, $deprecated or $extensions in a token",
                        format!("`{key}`"),
                    ),
                ));
            }
        }
    }
    Ok(token)
}

fn group_from(path: &str, map: Map<String, Value>) -> Result<TokenGroup, Failure> {
    let mut group = TokenGroup::default();
    for (key, value) in map {
        let at = join(path, &key);
        match key.as_str() {
            "$type" => group.kind = Some(kind_from(at, value)?),
            "$description" => group.description = Some(string_from(at, value)?),
            "$deprecated" => group.deprecated = Some(deprecated_from(at, value)?),
            "$extensions" => group.extensions = Some(value),
            _ if key.starts_with('$') => {
                return Err((
                    at,
                    expected(
                        "$type, $description, $deprecated or $extensions in a group",
                        format!("`{key}`"),
                    ),
                ));
            }
            _ if key.is_empty() || key.contains(['.', '{', '}']) => {
                return Err((
                    at,
                    expected(
                        "a non-empty token or group name without `.`, `{` or `}`",
                        format!("`{key}`"),
                    ),
                ));
            }
            _ => {
                let Value::Object(child) = value else {
                    return Err((at, expected("a token or group object", describe(&value))));
                };
                let node = node_from(&at, child)?;
                group.children.insert(key, node);
            }
        }
    }
    Ok(group)
}

fn kind_from(path: String, value: Value) -> Result<TokenType, Failure> {
    serde_json::from_value(value.clone())
        .map_err(|_| (path, expected("a DTCG token type", describe(&value))))
}

fn string_from(path: String, value: Value) -> Result<String, Failure> {
    match value {
        Value::String(s) => Ok(s),
        other => Err((path, expected("a string", describe(&other)))),
    }
}

fn deprecated_from(path: String, value: Value) -> Result<Deprecated, Failure> {
    serde_json::from_value(value.clone())
        .map_err(|_| (path, expected("a boolean or string", describe(&value))))
}

/// `over` laid on `base`: groups merge, a token replaces the base's whole, `$extensions` merge
/// as JSON with `over` winning at the leaves. Where one side has a token and the other a group,
/// `over` wins and the path is pushed to `conflicts`.
pub(crate) fn layer(
    base: &TokenGroup,
    over: &TokenGroup,
    path: &str,
    conflicts: &mut Vec<String>,
) -> TokenGroup {
    let mut children = IndexMap::new();
    for (key, node) in &base.children {
        let at = join(path, key);
        let merged = match (node, over.children.get(key)) {
            (_, None) => node.clone(),
            (TokenNode::Group(b), Some(TokenNode::Group(o))) => {
                TokenNode::Group(layer(b, o, &at, conflicts))
            }
            (TokenNode::Token(_), Some(o @ TokenNode::Token(_))) => o.clone(),
            (_, Some(o)) => {
                conflicts.push(at);
                o.clone()
            }
        };
        children.insert(key.clone(), merged);
    }
    for (key, node) in &over.children {
        if !base.children.contains_key(key) {
            children.insert(key.clone(), node.clone());
        }
    }
    TokenGroup {
        kind: over.kind.or(base.kind),
        description: over
            .description
            .clone()
            .or_else(|| base.description.clone()),
        deprecated: over.deprecated.clone().or_else(|| base.deprecated.clone()),
        extensions: match (&base.extensions, &over.extensions) {
            (Some(b), Some(o)) => Some(merge_json(b, o)),
            (b, o) => o.clone().or_else(|| b.clone()),
        },
        children,
    }
}

fn merge_json(base: &Value, over: &Value) -> Value {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            let mut out = b.clone();
            for (key, value) in o {
                let merged = match b.get(key) {
                    Some(existing) => merge_json(existing, value),
                    None => value.clone(),
                };
                out.insert(key.clone(), merged);
            }
            Value::Object(out)
        }
        _ => over.clone(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedToken {
    pub path: String,
    pub kind: TokenType,
    pub value: Value,
}

impl TokenGroup {
    /// Every token in document order with its type and its value, aliases replaced by their targets.
    /// Tokens that do not resolve are left out.
    pub fn resolved(&self) -> Vec<ResolvedToken> {
        let mut out = Vec::new();
        collect(self, self, "", &mut out);
        out
    }
}

const MAX_DEALIAS_DEPTH: usize = 64;
const MAX_DEALIAS_NODES: usize = 4096;

fn collect(root: &TokenGroup, group: &TokenGroup, path: &str, out: &mut Vec<ResolvedToken>) {
    for (key, node) in &group.children {
        let at = join(path, key);
        match node {
            TokenNode::Group(child) => collect(root, child, &at, out),
            TokenNode::Token(token) => {
                let mut seen = HashSet::new();
                seen.insert(at.clone());
                let mut budget = MAX_DEALIAS_NODES;
                let value = dealias(root, &token.value, &mut seen, 0, &mut budget);
                if let (Ok(kind), Some(value)) = (resolve(root, &at), value) {
                    out.push(ResolvedToken {
                        path: at,
                        kind,
                        value,
                    });
                }
            }
        }
    }
}

fn dealias(
    root: &TokenGroup,
    value: &Value,
    seen: &mut HashSet<String>,
    depth: usize,
    budget: &mut usize,
) -> Option<Value> {
    if depth > MAX_DEALIAS_DEPTH || *budget == 0 {
        return None;
    }
    *budget -= 1;
    if let Some(target) = alias(value) {
        if !seen.insert(target.to_owned()) {
            return None;
        }
        let (token, _) = match lookup(root, target) {
            Some(found) => found,
            None => {
                seen.remove(target);
                return None;
            }
        };
        let value = dealias(root, &token.value, seen, depth + 1, budget);
        seen.remove(target);
        return value;
    }
    match value {
        Value::Array(items) => items
            .iter()
            .map(|v| dealias(root, v, seen, depth + 1, budget))
            .collect::<Option<_>>()
            .map(Value::Array),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| Some((k.clone(), dealias(root, v, seen, depth + 1, budget)?)))
            .collect::<Option<_>>()
            .map(Value::Object),
        _ => Some(value.clone()),
    }
}

/// The token path of a `{token.path}` reference.
pub fn token_ref(s: &str) -> Option<&str> {
    let path = s.strip_prefix('{')?.strip_suffix('}')?;
    path.split('.')
        .all(|seg| !seg.is_empty() && !seg.starts_with('$') && !seg.contains(['{', '}']))
        .then_some(path)
}

pub(crate) enum Unresolved {
    Missing(String),
    Cycle(String),
    Untyped(String),
}

pub(crate) fn alias(value: &Value) -> Option<&str> {
    value.as_str().and_then(token_ref)
}

fn lookup<'a>(root: &'a TokenGroup, path: &str) -> Option<(&'a Token, Option<TokenType>)> {
    let (mut group, mut inherited) = (root, root.kind);
    let mut segs = path.split('.').peekable();
    while let Some(seg) = segs.next() {
        match group.children.get(seg)? {
            TokenNode::Token(token) => return segs.peek().is_none().then_some((token, inherited)),
            TokenNode::Group(child) => {
                inherited = child.kind.or(inherited);
                group = child;
            }
        }
    }
    None
}

/// The DTCG type of a token: its own `$type`, else its alias target's, else its nearest group's.
/// Always follows alias chains to a non-alias target so typed cycles and dangling aliases are caught.
pub(crate) fn resolve(root: &TokenGroup, path: &str) -> Result<TokenType, Unresolved> {
    let mut seen = HashSet::new();
    let mut current = path;
    seen.insert(current);
    let mut declared: Option<TokenType> = None;
    loop {
        let (token, inherited) =
            lookup(root, current).ok_or_else(|| Unresolved::Missing(current.to_owned()))?;
        if declared.is_none() {
            declared = token.kind;
        }
        match alias(&token.value) {
            Some(next) => {
                if !seen.insert(next) {
                    return Err(Unresolved::Cycle(next.to_owned()));
                }
                current = next;
            }
            None => {
                return declared
                    .or(inherited)
                    .ok_or_else(|| Unresolved::Untyped(current.to_owned()));
            }
        }
    }
}

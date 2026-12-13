use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_json::Value;

use crate::diagnostic::{Diagnostic, describe, expected, join};
use crate::icons::ICONS;
use crate::io::{MANIFEST, component_path, screen_path, theme_path};
use crate::model::{
    ACTIVE, Component, NESTED_PRIMITIVES, Node, PRIMITIVES, Props, Scalar, Screen, Spec,
    VOID_PRIMITIVES,
};
use crate::tokens::{
    Token, TokenGroup, TokenNode, TokenType, Unresolved, alias, resolve, token_ref,
};

/// Properties whose value must be a `{token.path}` reference to a token of the given type.
pub const DESIGN_PROPS: &[(&str, TokenType)] = &[
    ("color", TokenType::Color),
    ("background", TokenType::Color),
    ("padding", TokenType::Dimension),
    ("margin", TokenType::Dimension),
    ("gap", TokenType::Dimension),
    ("radius", TokenType::Dimension),
    ("typography", TokenType::Typography),
    ("shadow", TokenType::Shadow),
    ("border", TokenType::Border),
    ("opacity", TokenType::Number),
    ("track", TokenType::Dimension),
    ("scrim", TokenType::Color),
    ("width", TokenType::Dimension),
    ("borderLeft", TokenType::Color),
];

/// Keywords `width` accepts besides a dimension token.
const WIDTH_KEYWORDS: &[&str] = &["auto", "full"];

/// Keyword properties and the words each accepts.
pub const LAYOUT_PROPS: &[(&str, &[&str])] = &[
    ("direction", &["row", "column"]),
    ("align", &["start", "center", "end", "stretch", "baseline"]),
    (
        "justify",
        &["start", "center", "end", "between", "around", "evenly"],
    ),
    ("wrap", &["wrap", "nowrap"]),
    ("case", &["uppercase", "lowercase", "none"]),
    ("decoration", &["none", "underline"]),
];

/// Whole-number properties and their inclusive range.
pub const COUNT_PROPS: &[(&str, i64, i64)] =
    &[("level", 1, 6), ("columns", 1, 12), ("value", 0, 100)];

/// Properties that carry content rather than design, so they may hold literals.
pub const CONTENT_PROPS: &[&str] = &["src", "alt", "href", "type", "name", "placeholder", "label"];

/// Properties that mark meaning rather than style: a header row or cell, the active tab, and a
/// form control's checked, disabled or error state.
const FLAG_PROPS: &[&str] = &["header", "active", "checked", "disabled", "error"];

/// Form-control flags and the primitives that render each.
const CONTROL_FLAGS: &[(&str, &[&str])] = &[
    ("checked", &["checkbox", "switch"]),
    (
        "disabled",
        &[
            "button", "input", "select", "textarea", "checkbox", "switch",
        ],
    ),
    (
        "error",
        &["input", "select", "textarea", "checkbox", "switch"],
    ),
];

const FONT_WEIGHTS: &[&str] = &[
    "thin",
    "hairline",
    "extra-light",
    "ultra-light",
    "light",
    "normal",
    "regular",
    "book",
    "medium",
    "semi-bold",
    "demi-bold",
    "bold",
    "extra-bold",
    "ultra-bold",
    "black",
    "heavy",
    "extra-black",
    "ultra-black",
];

const STROKE_STYLES: &[&str] = &[
    "solid", "dashed", "dotted", "double", "groove", "ridge", "outset", "inset",
];

/// A composite field: its name, its token type (`None` for a boolean) and whether it is required.
type Field = (&'static str, Option<TokenType>, bool);

const BORDER: &[Field] = &[
    ("color", Some(TokenType::Color), true),
    ("width", Some(TokenType::Dimension), true),
    ("style", Some(TokenType::StrokeStyle), true),
];
const TRANSITION: &[Field] = &[
    ("duration", Some(TokenType::Duration), true),
    ("delay", Some(TokenType::Duration), true),
    ("timingFunction", Some(TokenType::CubicBezier), true),
];
const SHADOW: &[Field] = &[
    ("color", Some(TokenType::Color), true),
    ("offsetX", Some(TokenType::Dimension), true),
    ("offsetY", Some(TokenType::Dimension), true),
    ("blur", Some(TokenType::Dimension), true),
    ("spread", Some(TokenType::Dimension), true),
    ("inset", None, false),
];
const GRADIENT_STOP: &[Field] = &[
    ("color", Some(TokenType::Color), true),
    ("position", Some(TokenType::Number), true),
];
const TYPOGRAPHY: &[Field] = &[
    ("fontFamily", Some(TokenType::FontFamily), true),
    ("fontSize", Some(TokenType::Dimension), true),
    ("fontWeight", Some(TokenType::FontWeight), true),
    ("letterSpacing", Some(TokenType::Dimension), false),
    ("lineHeight", Some(TokenType::Number), true),
];

#[cfg(feature = "test-util")]
thread_local! {
    static CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times [`validate`] has run on this thread; callers cache its result and use
/// this to assert they didn't run it again for nothing. Thread-local so tests running
/// concurrently on other threads (Rust's test harness, or another `#[tokio::test]`'s
/// current-thread runtime) don't skew each other's count. Only built for tests: no caller
/// outside them reads it.
#[cfg(feature = "test-util")]
pub fn validate_calls() -> u64 {
    CALLS.with(|c| c.get())
}

/// Semantic checks over a structurally sound spec; empty when the spec is valid.
pub fn validate(spec: &Spec) -> Vec<Diagnostic> {
    #[cfg(feature = "test-util")]
    CALLS.with(|c| c.set(c.get() + 1));
    let themes: Vec<_> = spec
        .themes
        .keys()
        .map(|name| (name.as_str(), spec.theme(name).expect("a listed theme")))
        .collect();
    let mut v = Validator {
        spec,
        themes: &themes,
        out: Vec::new(),
    };
    for (name, root) in &themes {
        let theme = Theme {
            file: theme_path(name),
            name,
            root,
        };
        v.group(&theme, root, "");
    }
    let mut widths = HashMap::new();
    for (name, breakpoint) in &spec.breakpoints {
        let at = format!("breakpoints.{name}.width");
        if !(1..=8192).contains(&breakpoint.width) {
            v.push(
                Path::new(MANIFEST),
                at.clone(),
                expected(
                    "a breakpoint width from 1 to 8192",
                    format!("`{}`", breakpoint.width),
                ),
            );
        }
        if !(1..=8192).contains(&breakpoint.height) {
            v.push(
                Path::new(MANIFEST),
                format!("breakpoints.{name}.height"),
                expected(
                    "a breakpoint height from 1 to 8192",
                    format!("`{}`", breakpoint.height),
                ),
            );
        }
        match widths.get(&breakpoint.width) {
            Some(first) => {
                let found = format!("`{}`, also at {first}", breakpoint.width);
                v.push(
                    Path::new(MANIFEST),
                    at,
                    expected("a width no other breakpoint has", found),
                );
            }
            None => {
                widths.insert(breakpoint.width, at);
            }
        }
    }
    if let Some(page) = spec
        .page
        .as_ref()
        .filter(|p| !spec.components.contains_key(*p))
    {
        let names: Vec<_> = spec.components.keys().map(|k| format!("`{k}`")).collect();
        let want = format!("a component of the spec: {}", names.join(", "));
        v.push(
            Path::new(MANIFEST),
            "page".into(),
            expected(want, format!("`{page}`")),
        );
    }
    for (name, component) in &spec.components {
        v.component(&component_path(name), name, component);
    }
    for (name, screen) in &spec.screens {
        v.screen(&screen_path(name), screen);
    }
    v.out
}

struct Validator<'a> {
    spec: &'a Spec,
    themes: &'a [(&'a str, Cow<'a, TokenGroup>)],
    out: Vec<Diagnostic>,
}

struct Theme<'a> {
    file: PathBuf,
    name: &'a str,
    root: &'a TokenGroup,
}

fn missing(theme: &str, path: &str) -> String {
    expected(
        format!("a token defined in theme `{theme}`"),
        format!("`{{{path}}}`"),
    )
}

fn cycle(path: &str) -> String {
    expected(
        "an alias chain that ends in a value",
        format!("a cycle through `{{{path}}}`"),
    )
}

fn literal(value: &Scalar) -> String {
    match value {
        Scalar::Bool(b) => format!("literal `{b}`"),
        Scalar::Int(i) => format!("literal `{i}`"),
        Scalar::Float(f) => format!("literal `{f}`"),
        Scalar::Str(s) => format!("literal `{s}`"),
    }
}

fn is_hex_color(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

impl Validator<'_> {
    fn push(&mut self, file: &Path, path: String, message: String) {
        self.out.push(Diagnostic {
            file: file.to_owned(),
            path,
            message,
        });
    }

    fn group(&mut self, theme: &Theme, group: &TokenGroup, path: &str) {
        for (key, node) in &group.children {
            let at = join(path, key);
            match node {
                TokenNode::Group(child) => self.group(theme, child, &at),
                TokenNode::Token(token) => self.token(theme, token, &at),
            }
        }
    }

    fn token(&mut self, theme: &Theme, token: &Token, path: &str) {
        let at = join(path, "$value");
        match resolve(theme.root, path) {
            Ok(kind) => self.value(theme, &at, kind, &token.value),
            Err(Unresolved::Missing(target)) => {
                self.push(&theme.file, at, missing(theme.name, &target))
            }
            Err(Unresolved::Cycle(target)) => self.push(&theme.file, at, cycle(&target)),
            Err(Unresolved::Untyped(target)) if target == path => self.push(
                &theme.file,
                join(path, "$type"),
                expected("a $type on the token or an enclosing group", "none"),
            ),
            Err(Unresolved::Untyped(_)) => {}
        }
    }

    fn value(&mut self, theme: &Theme, path: &str, kind: TokenType, value: &Value) {
        if let Some(target) = alias(value) {
            let problem = match resolve(theme.root, target) {
                Ok(found) if found == kind => return,
                Ok(found) => expected(
                    format!("a {kind} token"),
                    format!("`{{{target}}}`, a {found} token"),
                ),
                Err(Unresolved::Missing(target)) => missing(theme.name, &target),
                Err(Unresolved::Cycle(target)) => cycle(&target),
                Err(Unresolved::Untyped(_)) => return,
            };
            return self.push(&theme.file, path.to_owned(), problem);
        }
        let want = match kind {
            TokenType::Color if value.as_str().is_some_and(is_hex_color) => return,
            TokenType::Color => "a hex colour such as `#34e7b8`",
            TokenType::Dimension => return self.measure(theme, path, value, &["px", "rem"]),
            TokenType::Duration => return self.measure(theme, path, value, &["ms", "s"]),
            TokenType::FontFamily => match value {
                Value::String(_) => return,
                Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_string) => {
                    for (i, item) in a.iter().enumerate() {
                        if alias(item).is_some() {
                            self.value(theme, &format!("{path}[{i}]"), TokenType::FontFamily, item);
                        }
                    }
                    return;
                }
                _ => "a font name or a list of font names",
            },
            TokenType::FontWeight
                if value.as_f64().is_some_and(|w| (1.0..=1000.0).contains(&w))
                    || value.as_str().is_some_and(|s| FONT_WEIGHTS.contains(&s)) =>
            {
                return;
            }
            TokenType::FontWeight => "a font weight from 1 to 1000 or a weight name",
            TokenType::Number if value.is_number() => return,
            TokenType::Number => "a number",
            TokenType::CubicBezier
                if value.as_array().is_some_and(|a| {
                    a.len() == 4
                        && a.iter().all(Value::is_number)
                        && [&a[0], &a[2]]
                            .iter()
                            .all(|x| x.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x)))
                }) =>
            {
                return;
            }
            TokenType::CubicBezier => "four numbers [x1, y1, x2, y2] with x1 and x2 in 0..1",
            TokenType::StrokeStyle
                if value.as_str().is_some_and(|s| STROKE_STYLES.contains(&s)) =>
            {
                return;
            }
            TokenType::StrokeStyle => "a stroke style keyword such as `solid`",
            TokenType::Border => return self.fields(theme, path, kind, value, BORDER),
            TokenType::Transition => return self.fields(theme, path, kind, value, TRANSITION),
            TokenType::Typography => return self.fields(theme, path, kind, value, TYPOGRAPHY),
            TokenType::Shadow => match value {
                Value::Array(layers) if !layers.is_empty() => {
                    for (i, layer) in layers.iter().enumerate() {
                        self.fields(theme, &format!("{path}[{i}]"), kind, layer, SHADOW);
                    }
                    return;
                }
                Value::Object(_) => return self.fields(theme, path, kind, value, SHADOW),
                _ => "a shadow object or a non-empty list of them",
            },
            TokenType::Gradient => match value {
                Value::Array(stops) if !stops.is_empty() => {
                    for (i, stop) in stops.iter().enumerate() {
                        let stop_path = format!("{path}[{i}]");
                        self.fields(theme, &stop_path, kind, stop, GRADIENT_STOP);
                        if let Some(pos) = stop.get("position").and_then(Value::as_f64)
                            && !(0.0..=1.0).contains(&pos)
                        {
                            self.push(
                                &theme.file,
                                join(&stop_path, "position"),
                                expected("a number from 0 to 1", format!("{pos}")),
                            );
                        }
                    }
                    return;
                }
                _ => "a non-empty list of gradient stops",
            },
        };
        self.push(
            &theme.file,
            path.to_owned(),
            expected(want, describe(value)),
        );
    }

    fn measure(&mut self, theme: &Theme, path: &str, value: &Value, units: &[&str]) {
        let valid = value.as_object().is_some_and(|m| {
            m.len() == 2
                && m.get("value").is_some_and(Value::is_number)
                && m.get("unit")
                    .and_then(Value::as_str)
                    .is_some_and(|u| units.contains(&u))
        });
        if !valid {
            let want = format!("{{\"value\": <number>, \"unit\": {}}}", units.join("|"));
            self.push(
                &theme.file,
                path.to_owned(),
                expected(want, describe(value)),
            );
        }
    }

    fn fields(
        &mut self,
        theme: &Theme,
        path: &str,
        kind: TokenType,
        value: &Value,
        fields: &[Field],
    ) {
        let Value::Object(map) = value else {
            return self.push(
                &theme.file,
                path.to_owned(),
                expected(format!("a {kind} object"), describe(value)),
            );
        };
        for (key, field) in map {
            let at = join(path, key);
            match fields.iter().find(|f| f.0 == key) {
                Some((_, Some(field_kind), _)) => self.value(theme, &at, *field_kind, field),
                Some((_, None, _)) if field.is_boolean() => {}
                Some((_, None, _)) => {
                    self.push(&theme.file, at, expected("a boolean", describe(field)))
                }
                None => {
                    let names: Vec<_> = fields.iter().map(|f| format!("`{}`", f.0)).collect();
                    self.push(
                        &theme.file,
                        at,
                        expected(format!("one of {}", names.join(", ")), format!("`{key}`")),
                    );
                }
            }
        }
        for (name, _, required) in fields {
            if *required && !map.contains_key(*name) {
                self.push(
                    &theme.file,
                    path.to_owned(),
                    expected(format!("field `{name}`"), "none"),
                );
            }
        }
    }

    fn component(&mut self, file: &Path, name: &str, component: &Component) {
        if !PRIMITIVES.contains(&component.primitive.as_str()) {
            self.push(
                file,
                "primitive".to_owned(),
                expected(
                    format!("a primitive ({})", PRIMITIVES.join(", ")),
                    format!("`{}`", component.primitive),
                ),
            );
        }
        if let Some(mantine) = &component.mantine {
            let name = &mantine.component;
            if !(name.starts_with(|c: char| c.is_ascii_uppercase())
                && name.chars().all(|c| c.is_ascii_alphanumeric()))
            {
                self.push(
                    file,
                    "mantine.component".to_owned(),
                    expected(
                        "a Mantine component name such as `Button`",
                        format!("`{name}`"),
                    ),
                );
            }
        }
        self.props(file, "props", &component.props);
        for (variant, props) in &component.variants {
            self.props(file, &format!("variants.{variant}"), props);
        }
        for (state, props) in &component.states {
            self.props(file, &format!("states.{state}"), props);
        }
        for (variant, states) in &component.variant_states {
            let at = format!("variant_states.{variant}");
            self.choice(
                file,
                &at,
                "variant",
                Some(variant),
                &component.variants,
                name,
            );
            for (state, props) in states {
                let at = join(&at, state);
                self.choice(file, &at, "state", Some(state), &component.states, name);
                self.props(file, &at, props);
            }
        }
        self.at(file, "at", &component.at);
        if let Some(cycle) = holds_itself(self.spec, name) {
            let found = cycle.join(" -> ");
            self.push(
                file,
                "children".to_owned(),
                expected("no component that holds itself", found),
            );
            return;
        }
        if VOID_PRIMITIVES.contains(&component.primitive.as_str()) && !component.children.is_empty()
        {
            let found = match component.children.len() {
                1 => "1 child".to_owned(),
                n => format!("{n} children"),
            };
            let want = format!("no children on primitive `{}`", component.primitive);
            self.push(file, "children".to_owned(), expected(want, found));
        }
        let mut ids = HashMap::new();
        let primitive = Some(component.primitive.as_str());
        for (i, child) in component.children.iter().enumerate() {
            self.node(file, &format!("children[{i}]"), child, primitive, &mut ids);
        }
        if !component.children.is_empty() {
            self.rows(file, "", &component.primitive, &component.children);
        }
    }

    fn at(&mut self, file: &Path, path: &str, at: &IndexMap<String, Props>) {
        for (breakpoint, props) in at {
            let path = join(path, breakpoint);
            if !self.spec.breakpoints.contains_key(breakpoint) {
                let names: Vec<_> = self
                    .spec
                    .breakpoints
                    .keys()
                    .map(|k| format!("`{k}`"))
                    .collect();
                let want = format!("a breakpoint of spec.yaml: {}", names.join(", "));
                self.push(
                    file,
                    path.clone(),
                    expected(want, format!("`{breakpoint}`")),
                );
            }
            self.props(file, &path, props);
        }
    }

    fn props(&mut self, file: &Path, path: &str, props: &Props) {
        for (key, value) in props {
            let at = join(path, key);
            let want = DESIGN_PROPS.iter().find(|(k, _)| k == key).map(|(_, t)| *t);
            let reference = match value {
                Scalar::Str(s) => token_ref(s),
                _ => None,
            };
            if let Some((_, words)) = LAYOUT_PROPS.iter().find(|(k, _)| k == key) {
                if !matches!(value, Scalar::Str(s) if words.contains(&s.as_str())) {
                    let names: Vec<_> = words.iter().map(|w| format!("`{w}`")).collect();
                    let want = format!("one of {}", names.join(", "));
                    self.push(file, at, expected(want, literal(value)));
                }
                continue;
            }
            if FLAG_PROPS.contains(&key.as_str()) {
                if !matches!(value, Scalar::Bool(_)) {
                    self.push(file, at, expected("`true` or `false`", literal(value)));
                }
                continue;
            }
            if key == "icon" {
                if !matches!(value, Scalar::Str(s) if ICONS.iter().any(|(name, _)| name == s)) {
                    let want = "a vendored Tabler icon such as `arrow-right`";
                    self.push(file, at, expected(want, literal(value)));
                }
                continue;
            }
            if key == "hidden" {
                if !matches!(value, Scalar::Bool(true)) {
                    self.push(file, at, expected("`true`", literal(value)));
                }
                continue;
            }
            if key == "width" && reference.is_none() {
                if !matches!(value, Scalar::Str(s) if WIDTH_KEYWORDS.contains(&s.as_str())) {
                    let want = "`auto`, `full` or a {token} reference to a dimension token";
                    self.push(file, at, expected(want, literal(value)));
                }
                continue;
            }
            if let Some((_, min, max)) = COUNT_PROPS.iter().find(|(k, ..)| k == key) {
                if !matches!(value, Scalar::Int(n) if (min..=max).contains(&n)) {
                    let want = format!("a whole number from {min} to {max}");
                    self.push(file, at, expected(want, literal(value)));
                }
                continue;
            }
            if CONTENT_PROPS.contains(&key.as_str()) {
                if !matches!(value, Scalar::Str(_)) {
                    self.push(file, at, expected("a string", literal(value)));
                }
                continue;
            }
            match (reference, want) {
                (Some(target), Some(kind)) => self.reference(file, at, target, Some(kind)),
                (None, Some(kind)) => self.push(
                    file,
                    at,
                    expected(
                        format!("a {{token}} reference to a {kind} token"),
                        literal(value),
                    ),
                ),
                (_, None) => self.push(file, at, expected("a known property", format!("`{key}`"))),
            }
        }
    }

    fn reference(&mut self, file: &Path, path: String, target: &str, want: Option<TokenType>) {
        if self.themes.is_empty() {
            return self.push(
                file,
                path,
                expected(
                    "a token defined in a theme (spec.yaml lists none)",
                    format!("`{{{target}}}`"),
                ),
            );
        }
        for (name, root) in self.themes {
            let problem = match (resolve(root, target), want) {
                (Ok(found), Some(kind)) if found != kind => expected(
                    format!("a {kind} token"),
                    format!("`{{{target}}}`, a {found} token in theme `{name}`"),
                ),
                (Err(Unresolved::Missing(at)), _) if at == target => missing(name, target),
                _ => continue,
            };
            self.push(file, path.clone(), problem);
        }
    }

    fn screen(&mut self, file: &Path, screen: &Screen) {
        let mut ids = HashMap::<String, String>::new();
        for (i, node) in screen.body.iter().enumerate() {
            self.node(file, &format!("body[{i}]"), node, None, &mut ids);
        }
    }

    fn node(
        &mut self,
        file: &Path,
        path: &str,
        node: &Node,
        parent: Option<&str>,
        ids: &mut HashMap<String, String>,
    ) {
        self.id(file, path, node, ids);
        let primitive = match self.spec.components.get(&node.component) {
            Some(component) => component.primitive.as_str(),
            None => node.component.as_str(),
        };
        let holds = NESTED_PRIMITIVES.iter().find(|(p, _)| Some(*p) == parent);
        let home = NESTED_PRIMITIVES.iter().find(|(_, c)| *c == primitive);
        if let Some((parent, child)) = holds.filter(|(_, c)| *c != primitive) {
            let want = format!("a `{child}` inside a `{parent}`");
            self.push(
                file,
                join(path, "component"),
                expected(want, format!("`{primitive}`")),
            );
        } else if let Some((home, _)) = home.filter(|(p, _)| Some(*p) != parent) {
            let found = parent.map_or("a node at the top level".to_owned(), |p| {
                format!("one inside a `{p}`")
            });
            let want = format!("a `{primitive}` only inside a `{home}`");
            self.push(file, join(path, "component"), expected(want, found));
        }
        if primitive == "icon" {
            let props = self.spec.props(node);
            if !props.contains_key("icon") {
                let want = "an `icon` prop naming a Tabler icon";
                self.push(file, join(path, "props.icon"), expected(want, "none"));
            }
        }
        let props = self.spec.props(node);
        for (flag, on) in CONTROL_FLAGS {
            if props.contains_key(*flag) && !on.contains(&primitive) {
                let names: Vec<_> = on.iter().map(|p| format!("`{p}`")).collect();
                let (last, rest) = names.split_last().unwrap();
                let want = format!("`{flag}` only on {} or {last}", rest.join(", "));
                let found = format!("one on `{primitive}`");
                self.push(
                    file,
                    join(path, &format!("props.{flag}")),
                    expected(want, found),
                );
            }
        }
        if primitive == "modal" && !props.contains_key("background") {
            let want = "a `background` prop, so the modal is opaque over its scrim";
            self.push(file, join(path, "props.background"), expected(want, "none"));
        }
        let children = self.spec.children(node);
        if !node.children.is_empty() || children.is_empty() {
            self.rows(file, path, primitive, &node.children);
        }
        if VOID_PRIMITIVES.contains(&primitive) && !children.is_empty() {
            let found = match children.len() {
                1 => "1 child".to_owned(),
                n => format!("{n} children"),
            };
            let want = format!("no children on primitive `{primitive}`");
            self.push(file, join(path, "children"), expected(want, found));
        }
        match self.spec.components.get(&node.component) {
            Some(component) => {
                let (name, variant, state) = (
                    &node.component,
                    node.variant.as_deref(),
                    node.state.as_deref(),
                );
                let at = |field| join(path, field);
                self.choice(
                    file,
                    &at("variant"),
                    "variant",
                    variant,
                    &component.variants,
                    name,
                );
                self.choice(file, &at("state"), "state", state, &component.states, name);
            }
            None if PRIMITIVES.contains(&node.component.as_str()) => {
                for (field, value) in [("variant", &node.variant), ("state", &node.state)] {
                    if let Some(value) = value {
                        let want = format!("no {field} on primitive `{}`", node.component);
                        self.push(
                            file,
                            join(path, field),
                            expected(want, format!("`{value}`")),
                        );
                    }
                }
            }
            None => self.push(
                file,
                join(path, "component"),
                expected(
                    "a component listed in spec.yaml or a primitive",
                    format!("`{}`", node.component),
                ),
            ),
        }
        self.select(file, &join(path, "select"), node);
        self.props(file, &join(path, "props"), &node.props);
        self.at(file, &join(path, "at"), &node.at);
        for (i, child) in node.children.iter().enumerate() {
            self.node(
                file,
                &format!("{path}.children[{i}]"),
                child,
                Some(primitive),
                ids,
            );
        }
        if node.children.is_empty()
            && holds_itself(self.spec, &node.component).is_none()
            && let Some(component) = self.spec.components.get(&node.component)
        {
            let at = format!("{path}({})", node.component);
            let mut budget = MAX_EXPANDED_NODES;
            self.body_ids(file, &at, &component.children, ids, 0, &mut budget);
        }
    }

    /// A table's header rows: at least one row or cell is a header, and header rows come first.
    fn rows(&mut self, file: &Path, path: &str, primitive: &str, rows: &[Node]) {
        if primitive != "table" {
            return;
        }
        let spec = self.spec;
        let header = |node: &Node| spec.props(node).get("header") == Some(&Scalar::Bool(true));
        let mut body = false;
        let mut headed = false;
        for (i, row) in rows.iter().enumerate() {
            headed |= header(row) || spec.children(row).iter().any(header);
            if !header(row) {
                body = true;
            } else if body {
                let at = join(path, &format!("children[{i}].props.header"));
                let want = "header rows before every other row";
                self.push(file, at, expected(want, "a header row after a body row"));
            }
        }
        if !headed {
            let want = "a header row or header cell";
            self.push(file, join(path, "children"), expected(want, "none"));
        }
    }

    fn id(&mut self, file: &Path, path: &str, node: &Node, ids: &mut HashMap<String, String>) {
        let Some(id) = &node.id else { return };
        let at = join(path, "id");
        match ids.get(id) {
            Some(first) => {
                let found = format!("`{id}`, also at {first}");
                self.push(file, at, expected("an id unique within the screen", found));
            }
            None => {
                ids.insert(id.clone(), at);
            }
        }
    }

    /// Checks the ids a component's children bring into the node that holds them.
    fn body_ids(
        &mut self,
        file: &Path,
        path: &str,
        nodes: &[Node],
        ids: &mut HashMap<String, String>,
        depth: usize,
        budget: &mut usize,
    ) {
        if depth > MAX_TREE_DEPTH || *budget == 0 {
            self.push(
                file,
                path.to_owned(),
                expected(
                    format!(
                        "a component tree within {MAX_TREE_DEPTH} levels and {MAX_EXPANDED_NODES} nodes"
                    ),
                    "a deeper or larger expansion",
                ),
            );
            return;
        }
        for (i, node) in nodes.iter().enumerate() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let at = format!("{path}.children[{i}]");
            self.id(file, &at, node, ids);
            let cyclic =
                node.children.is_empty() && holds_itself(self.spec, &node.component).is_some();
            let body = if cyclic {
                Cow::Borrowed(&[][..])
            } else {
                self.spec.children(node)
            };
            let at = if node.children.is_empty() && !body.is_empty() {
                format!("{at}({})", node.component)
            } else {
                at
            };
            self.body_ids(file, &at, &body, ids, depth + 1, budget);
        }
    }

    /// A `select` names the id of one direct child of the component's own children, and that
    /// child's component defines the `active` variant.
    fn select(&mut self, file: &Path, at: &str, node: &Node) {
        let Some(select) = &node.select else { return };
        let found = format!("`{select}`");
        if !node.children.is_empty() {
            let want = "no `select` on a node that lists its own children";
            return self.push(file, at.to_owned(), expected(want, found));
        }
        let defaults = self
            .spec
            .components
            .get(&node.component)
            .map_or(&[][..], |c| &c.children[..]);
        let Some(child) = defaults.iter().find(|c| c.id.as_ref() == Some(select)) else {
            let ids: Vec<_> = defaults.iter().filter_map(|c| c.id.as_deref()).collect();
            let want = if ids.is_empty() {
                format!("no `select` (`{}` has no child with an id)", node.component)
            } else {
                format!("one of {}", ids.join(", "))
            };
            return self.push(file, at.to_owned(), expected(want, found));
        };
        let defines = |c: &Component| c.variants.contains_key(ACTIVE);
        if !self
            .spec
            .components
            .get(&child.component)
            .is_some_and(defines)
        {
            let want = format!("a child whose component defines the `{ACTIVE}` variant");
            let found = format!("{found}, a `{}`", child.component);
            self.push(file, at.to_owned(), expected(want, found));
        }
    }

    fn choice(
        &mut self,
        file: &Path,
        at: &str,
        field: &str,
        value: Option<&str>,
        options: &IndexMap<String, Props>,
        component: &str,
    ) {
        let Some(value) = value.filter(|v| !options.contains_key(*v)) else {
            return;
        };
        let want = if options.is_empty() {
            format!("no {field} (component `{component}` defines none)")
        } else {
            let names: Vec<_> = options.keys().map(|k| format!("`{k}`")).collect();
            format!("a {field} of `{component}`: {}", names.join(", "))
        };
        self.push(file, at.to_owned(), expected(want, format!("`{value}`")));
    }
}

const MAX_TREE_DEPTH: usize = 64;
const MAX_EXPANDED_NODES: usize = 50_000;

/// The chain `name -> … -> name` when a component holds itself through the children it renders.
pub(crate) fn holds_itself(spec: &Spec, name: &str) -> Option<Vec<String>> {
    fn reach<'a>(
        spec: &'a Spec,
        nodes: &'a [Node],
        target: &str,
        chain: &mut Vec<String>,
        clear: &mut HashSet<&'a str>,
        depth: usize,
    ) -> bool {
        if depth > MAX_TREE_DEPTH {
            return false;
        }
        for node in nodes {
            if node.component == target {
                chain.push(target.to_owned());
                return true;
            }
            if reach(spec, &node.children, target, chain, clear, depth + 1) {
                return true;
            }
            let Some(component) = spec.components.get(&node.component) else {
                continue;
            };
            if node.children.is_empty()
                && !clear.contains(node.component.as_str())
                && !chain.contains(&node.component)
            {
                chain.push(node.component.clone());
                if reach(spec, &component.children, target, chain, clear, depth + 1) {
                    return true;
                }
                chain.pop();
                clear.insert(node.component.as_str());
            }
        }
        false
    }
    let component = spec.components.get(name)?;
    let mut chain = vec![name.to_owned()];
    let mut clear = HashSet::new();
    reach(spec, &component.children, name, &mut chain, &mut clear, 0).then_some(chain)
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_json::Value;

use crate::bind::{
    FILTERS, LOCALE, STRINGS_ROOT, Scope, condition, has_template, interpolate, is_name, is_path,
    lookup, references, root_of,
};
use crate::diagnostic::{Diagnostic, describe, expected, join};
use crate::io::{MANIFEST, component_path, screen_path, theme_path};
use crate::model::{
    Action, Component, Node, PRIMITIVES, Props, Scalar, Screen, Spec, VOID_PRIMITIVES,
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
    ("rule", TokenType::Border),
    ("rule_top", TokenType::Border),
    ("rule_left", TokenType::Border),
    ("basis", TokenType::Dimension),
    ("fixed", TokenType::Dimension),
    ("maxwidth", TokenType::Dimension),
    ("gradient", TokenType::Gradient),
    ("padding_x", TokenType::Dimension),
    ("padding_y", TokenType::Dimension),
    ("padding_top", TokenType::Dimension),
    ("padding_left", TokenType::Dimension),
    ("padding_bottom", TokenType::Dimension),
    ("margin_right", TokenType::Dimension),
    ("margin_top", TokenType::Dimension),
    ("margin_bottom", TokenType::Dimension),
    ("rule_right", TokenType::Border),
    ("height", TokenType::Dimension),
    ("navwidth", TokenType::Dimension),
    ("minwidth", TokenType::Dimension),
    ("minheight", TokenType::Dimension),
    ("maxheight", TokenType::Dimension),
    ("rowgap", TokenType::Dimension),
    ("colgap", TokenType::Dimension),
    ("duration", TokenType::Duration),
];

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
    ("textalign", &["start", "center", "end"]),
    ("center", &["inline"]),
    ("clip", &["hidden", "auto"]),
    ("whitespace", &["nowrap", "normal"]),
    ("display", &["none"]),
    ("textwrap", &["balance", "pretty", "wrap", "nowrap"]),
    ("optical", &["auto", "none"]),
    ("numerals", &["tabular-nums", "proportional-nums"]),
    ("container", &["inline-size", "normal"]),
    ("fit", &["cover", "contain", "fill", "scale-down"]),
    ("crop", &["center", "top", "bottom", "left", "right"]),
];

/// Whole-number properties and their inclusive range.
pub const COUNT_PROPS: &[(&str, i64, i64)] =
    &[("level", 1, 6), ("columns", 1, 12), ("span", 1, 12)];

/// Properties that carry content rather than design, so they may hold literals.
pub const CONTENT_PROPS: &[&str] = &[
    "src",
    "alt",
    "href",
    "target",
    "rel",
    "type",
    "name",
    "placeholder",
    "slot",
    "fill",
    "label",
    "head",
    "open",
    "tab",
    "tablist",
    "kind",
    "shows",
    "initial",
    "series",
    "x",
    "y",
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

/// Semantic checks over a structurally sound spec; empty when the spec is valid.
pub fn validate(spec: &Spec) -> Vec<Diagnostic> {
    let mut v = Validator {
        spec,
        out: Vec::new(),
        roots: None,
    };
    for (name, root) in &spec.themes {
        let theme = Theme {
            file: theme_path(name),
            name,
            root,
        };
        v.group(&theme, root, "");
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
    for (name, bytes) in &spec.assets {
        v.asset(name, bytes);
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
    out: Vec<Diagnostic>,
    roots: Option<Vec<String>>,
}

const ROOTS: &[&str] = &["param", "form", "ui", "index", STRINGS_ROOT];
const ACTION_PRIMITIVES: &[&str] = &["button", "link", "card", "row", "item"];
const CHARTS: &[&str] = &["line", "bar", "sparkline"];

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
            TokenType::Dimension => return self.measure(theme, path, value, &["px", "rem", "css"]),
            TokenType::Duration => return self.measure(theme, path, value, &["ms", "s"]),
            TokenType::FontFamily
                if value.is_string()
                    || value
                        .as_array()
                        .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string)) =>
            {
                return;
            }
            TokenType::FontFamily => "a font name or a list of font names",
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
                        self.fields(theme, &format!("{path}[{i}]"), kind, stop, GRADIENT_STOP);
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
                && m.get("unit").and_then(Value::as_str).is_some_and(|u| {
                    units.contains(&u)
                        && match u {
                            "css" => m
                                .get("value")
                                .and_then(Value::as_str)
                                .is_some_and(css_expression),
                            _ => m.get("value").is_some_and(Value::is_number),
                        }
                })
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
        self.props(file, "props", &component.props);
        if component.primitive == "figure" {
            self.figure(file, &component.props);
        }
        for (variant, props) in &component.variants {
            self.props(file, &format!("variants.{variant}"), props);
        }
        for (state, props) in &component.states {
            self.props(file, &format!("states.{state}"), props);
        }
        for (query, props) in &component.at {
            let at = format!("at.{query}");
            if max_width(query.strip_prefix("container:").unwrap_or(query)).is_none() {
                self.push(
                    file,
                    at.clone(),
                    expected("`max-width:<px>`", format!("`{query}`")),
                );
            }
            self.props(file, &at, props);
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
        if let Some(cycle) = holds_itself(self.spec, name) {
            let found = cycle.join(" -> ");
            self.push(
                file,
                "children".to_owned(),
                expected("no component that holds itself", found),
            );
            return;
        }
        let mut ids = HashMap::new();
        for (i, child) in component.children.iter().enumerate() {
            self.node(file, &format!("children[{i}]"), child, &mut ids);
        }
    }

    fn asset(&mut self, name: &str, bytes: &[u8]) {
        if !name.ends_with(".svg") {
            return;
        }
        let text = String::from_utf8_lossy(bytes).to_lowercase();
        let found = ["<script", "javascript:", "<foreignobject"]
            .into_iter()
            .find(|word| text.contains(word));
        if let Some(word) = found {
            self.push(
                Path::new(name),
                String::new(),
                expected("an svg without scripts", format!("`{word}`")),
            );
        }
    }

    fn sources(&self, src: &str) -> Vec<String> {
        if !has_template(src) {
            return vec![src.to_owned()];
        }
        self.spec
            .strings
            .iter()
            .map(|(locale, strings)| {
                let scope = Scope::from([
                    (STRINGS_ROOT.to_owned(), strings.clone()),
                    (LOCALE.to_owned(), serde_json::Value::String(locale.clone())),
                ]);
                interpolate(src, &scope)
            })
            .collect()
    }

    fn figure(&mut self, file: &Path, props: &Props) {
        let svg = match props.get("src") {
            None => true,
            Some(Scalar::Str(s)) => self
                .sources(s)
                .iter()
                .all(|s| s.ends_with(".svg") && self.spec.assets.contains_key(s)),
            Some(_) => false,
        };
        if !svg {
            let found = props.get("src").map_or("no src".to_owned(), literal);
            self.push(
                file,
                "props.src".to_owned(),
                expected("an svg file under assets/", found),
            );
        }
    }

    fn props(&mut self, file: &Path, path: &str, props: &Props) {
        for (key, value) in props {
            let at = join(path, key);
            if key == "src"
                && let Scalar::Str(s) = value
                && s.starts_with("assets/")
                && let Some(missing) = self
                    .sources(s)
                    .into_iter()
                    .find(|s| !self.spec.assets.contains_key(s))
            {
                self.push(
                    file,
                    at,
                    expected("a file under assets/", format!("`{missing}`")),
                );
                continue;
            }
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
            if let Some((_, min, max)) = COUNT_PROPS.iter().find(|(k, ..)| k == key) {
                if !matches!(value, Scalar::Int(n) if (min..=max).contains(&n)) {
                    let want = format!("a whole number from {min} to {max}");
                    self.push(file, at, expected(want, literal(value)));
                }
                continue;
            }
            match (reference, want) {
                (Some(target), _) => self.reference(file, at, target, want),
                (None, Some(kind)) => self.push(
                    file,
                    at,
                    expected(
                        format!("a {{token}} reference to a {kind} token"),
                        literal(value),
                    ),
                ),
                (None, None) if CONTENT_PROPS.contains(&key.as_str()) => {}
                (None, None) => {
                    self.push(file, at, expected("a known property", format!("`{key}`")))
                }
            }
        }
    }

    fn reference(&mut self, file: &Path, path: String, target: &str, want: Option<TokenType>) {
        if self.spec.themes.is_empty() {
            return self.push(
                file,
                path,
                expected(
                    "a token defined in a theme (spec.yaml lists none)",
                    format!("`{{{target}}}`"),
                ),
            );
        }
        for (name, root) in &self.spec.themes {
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
        let mut roots: Vec<String> = ROOTS.iter().map(|r| (*r).to_owned()).collect();
        for (i, param) in screen.params.iter().enumerate() {
            if !is_name(param) {
                let at = format!("params[{i}]");
                self.push(
                    file,
                    at,
                    expected("a name of letters, digits, _ and -", format!("`{param}`")),
                );
            }
        }
        for (name, source) in &screen.data {
            let at = format!("data.{name}");
            if !is_name(name) || ROOTS.contains(&name.as_str()) {
                let want = "a source name that is not param, form, ui or index";
                self.push(file, at.clone(), expected(want, format!("`{name}`")));
            }
            if source.get.is_empty() {
                self.push(
                    file,
                    join(&at, "get"),
                    expected("a path to GET", "an empty string"),
                );
            }
            for (path, filters) in references(&source.get) {
                self.reference_path(
                    file,
                    &join(&at, "get"),
                    &path,
                    &filters,
                    &["param", "form", "ui"],
                );
                if let Some(param) = path.strip_prefix("param.")
                    && !screen.params.iter().any(|p| p == root_of(param))
                {
                    let want = format!("a param of this screen ({})", screen.params.join(", "));
                    self.push(file, join(&at, "get"), expected(want, format!("`{path}`")));
                }
            }
            match source.fixture.as_deref() {
                Some(f) if self.spec.fixtures.contains_key(f) => {}
                other => {
                    let found = other.map_or("none".to_owned(), |f| format!("`{f}`"));
                    self.push(
                        file,
                        join(&at, "fixture"),
                        expected("a JSON file under fixtures/", found),
                    );
                }
            }
            roots.push(name.clone());
        }
        self.roots = Some(roots);
        self.template(file, "title", &screen.title);
        let mut ids = HashMap::<String, String>::new();
        for (i, node) in screen.body.iter().enumerate() {
            self.node(file, &format!("body[{i}]"), node, &mut ids);
        }
        self.roots = None;
    }

    fn reference_path(
        &mut self,
        file: &Path,
        at: &str,
        path: &str,
        filters: &[String],
        only: &[&str],
    ) {
        if !is_path(path) {
            let want = "a dotted path of names and indexes";
            return self.push(file, at.to_owned(), expected(want, format!("`{path}`")));
        }
        let root = root_of(path);
        let known = match &self.roots {
            Some(roots) => roots.iter().any(|r| r == root),
            None => true,
        };
        if root == STRINGS_ROOT && known {
            self.string_key(file, at, path);
        }
        let allowed = only.is_empty() || only.contains(&root);
        if !known || !allowed {
            let names = match (&self.roots, only.is_empty()) {
                (Some(roots), true) => roots.join(", "),
                _ => only.join(", "),
            };
            let want = format!("a path that starts with one of {names}");
            self.push(file, at.to_owned(), expected(want, format!("`{path}`")));
        }
        for filter in filters {
            let name = filter.split(':').next().unwrap_or("").trim();
            if !FILTERS.contains(&name) {
                let want = format!("a filter of {}", FILTERS.join(", "));
                self.push(file, at.to_owned(), expected(want, format!("`{name}`")));
            }
        }
    }

    fn string_key(&mut self, file: &Path, at: &str, path: &str) {
        if self.spec.strings.is_empty() {
            let want = "texts under strings/<locale>.yaml";
            return self.push(
                file,
                at.to_owned(),
                expected(want, format!("`{path}` and no strings")),
            );
        }
        let missing: Vec<&str> = self
            .spec
            .strings
            .iter()
            .filter(|(_, value)| {
                let scope = crate::bind::Scope::from([(STRINGS_ROOT.to_owned(), (*value).clone())]);
                !matches!(lookup(&scope, path), Some(v) if v.is_string())
            })
            .map(|(locale, _)| locale.as_str())
            .collect();
        if !missing.is_empty() {
            let want = format!("a string key defined in every locale: `{path}`");
            self.push(
                file,
                at.to_owned(),
                expected(want, format!("missing in {}", missing.join(", "))),
            );
        }
    }

    fn template(&mut self, file: &Path, at: &str, text: &str) {
        for (path, filters) in references(text) {
            self.reference_path(file, at, &path, &filters, &[]);
        }
    }

    fn binding(&mut self, file: &Path, path: &str, node: &Node, primitive: &str) {
        if let Some(each) = &node.each {
            let at = join(path, "each");
            self.reference_path(file, &at, each, &[], &[]);
        }
        if node.bind.is_some() {
            if node.each.is_none() {
                let at = join(path, "as");
                self.push(file, at, expected("`as` only with `each`", "`as` alone"));
            } else if let Some(name) = node.bind.as_deref().filter(|n| !is_name(n)) {
                let at = join(path, "as");
                self.push(
                    file,
                    at,
                    expected("a name of letters, digits, _ and -", format!("`{name}`")),
                );
            }
        }
        if let Some(when) = &node.when {
            let at = join(path, "when");
            let (target, op) = condition(when);
            if matches!(op, Some((_, rhs)) if rhs.is_empty()) {
                self.push(
                    file,
                    at.clone(),
                    expected("a value after the operator", format!("`{when}`")),
                );
            }
            self.reference_path(file, &at, target, &[], &[]);
        }
        if let Some(text) = &node.text {
            self.template(file, &join(path, "text"), text);
        }
        for (key, value) in &node.props {
            if let Scalar::Str(s) = value {
                self.template(file, &join(&join(path, "props"), key), s);
            }
        }
        if let Some(action) = &node.action {
            self.action(file, &join(path, "action"), action, primitive);
        }
        if primitive == "chart" {
            self.chart(file, path, node);
        }
    }

    fn chart(&mut self, file: &Path, path: &str, node: &Node) {
        let props = self.spec.props(node);
        let get = |k: &str| match props.get(k) {
            Some(Scalar::Str(s)) => Some(s.as_str()),
            _ => None,
        };
        let kind = get("kind").unwrap_or("");
        if !CHARTS.contains(&kind) {
            let want = format!("`kind` of {}", CHARTS.join(", "));
            self.push(
                file,
                join(path, "props.kind"),
                expected(want, format!("`{kind}`")),
            );
        }
        match get("series") {
            Some(series) => {
                self.reference_path(file, &join(path, "props.series"), series, &[], &[])
            }
            None => self.push(
                file,
                join(path, "props.series"),
                expected("a `series` path", "none"),
            ),
        }
        let needs_x = kind != "sparkline";
        for (key, needed) in [("x", needs_x), ("y", true)] {
            match get(key) {
                Some(p) if is_path(p) => {}
                Some(p) => {
                    let want = "a dotted path of names and indexes";
                    self.push(
                        file,
                        join(path, &format!("props.{key}")),
                        expected(want, format!("`{p}`")),
                    );
                }
                None if needed => {
                    let want = format!("a `{key}` path inside a point");
                    self.push(
                        file,
                        join(path, &format!("props.{key}")),
                        expected(want, "none"),
                    );
                }
                None => {}
            }
        }
    }

    fn action(&mut self, file: &Path, at: &str, action: &Action, primitive: &str) {
        if !ACTION_PRIMITIVES.contains(&primitive) {
            let want = format!("an action only on {}", ACTION_PRIMITIVES.join(", "));
            return self.push(
                file,
                at.to_owned(),
                expected(want, format!("primitive `{primitive}`")),
            );
        }
        let verbs = [
            action.navigate.is_some(),
            action.open.is_some(),
            action.post.is_some(),
            action.refresh.is_some(),
            action.back.is_some(),
            !action.set.is_empty(),
        ];
        if verbs.iter().filter(|v| **v).count() != 1 {
            let want = "exactly one of navigate, open, post, refresh, back, set";
            return self.push(file, at.to_owned(), expected(want, "none or several"));
        }
        if let Some(target) = &action.navigate {
            match self.spec.screens.get(target) {
                None => {
                    let names: Vec<_> =
                        self.spec.screens.keys().map(|k| format!("`{k}`")).collect();
                    let want = format!("a screen of the spec: {}", names.join(", "));
                    self.push(
                        file,
                        join(at, "navigate"),
                        expected(want, format!("`{target}`")),
                    );
                }
                Some(screen) => {
                    for key in action.params.keys() {
                        if !screen.params.contains(key) {
                            let want = format!(
                                "a param of screen `{target}` ({})",
                                screen.params.join(", ")
                            );
                            self.push(
                                file,
                                join(&join(at, "params"), key),
                                expected(want, format!("`{key}`")),
                            );
                        }
                    }
                }
            }
        }
        if let Some(then) = &action.then {
            self.then(file, &join(at, "then"), then, action.post.is_some());
        }
        for (key, value) in action.params.iter().chain(action.set.iter()) {
            if let Scalar::Str(s) = value {
                self.template(file, &join(at, key), s);
            }
        }
        for name in action.set.keys() {
            if !is_name(name) {
                let want = "a name of letters, digits, _ and -";
                self.push(
                    file,
                    join(&join(at, "set"), name),
                    expected(want, format!("`{name}`")),
                );
            }
        }
        if let Some(open) = &action.open {
            self.template(file, &join(at, "open"), open);
        }
        if let Some(post) = &action.post {
            self.template(file, &join(&join(at, "post"), "url"), &post.url);
            if let Some(method) = &post.method {
                if !["post", "put", "delete"].contains(&method.as_str()) {
                    self.push(
                        file,
                        join(&join(at, "post"), "method"),
                        expected("post, put or delete", format!("`{method}`")),
                    );
                }
            }
            if !post.url.starts_with('/')
                && !post.url.starts_with("http")
                && !post.url.starts_with("{{")
            {
                let want = "a url starting with / or http";
                self.push(
                    file,
                    join(&join(at, "post"), "url"),
                    expected(want, format!("`{}`", post.url)),
                );
            }
        }
    }

    fn then(&mut self, file: &Path, at: &str, then: &Value, posted: bool) {
        let ok = match then {
            Value::String(s) => matches!(s.as_str(), "refresh" | "back"),
            Value::Object(map) => {
                map.keys().all(|k| k == "navigate" || k == "params")
                    && map
                        .get("navigate")
                        .and_then(Value::as_str)
                        .is_some_and(|n| self.spec.screens.contains_key(n))
            }
            _ => false,
        };
        if !ok || !posted {
            let want = if posted {
                "`refresh`, `back` or {navigate: <screen>}"
            } else {
                "`then` only with `post`"
            };
            self.push(file, at.to_owned(), expected(want, describe(then)));
        }
    }

    fn node(&mut self, file: &Path, path: &str, node: &Node, ids: &mut HashMap<String, String>) {
        self.id(file, path, node, ids);
        let primitive = match self.spec.components.get(&node.component) {
            Some(component) => component.primitive.as_str(),
            None => node.component.as_str(),
        };
        let children = self.spec.children(node);
        if node
            .children
            .iter()
            .any(|child| child.props.contains_key("fill"))
        {
            let slots = self
                .spec
                .components
                .get(&node.component)
                .map(|c| c.children.as_slice())
                .unwrap_or_default();
            let mut used = std::collections::HashSet::new();
            for (i, child) in node.children.iter().enumerate() {
                let fill = child.props.get("fill");
                if !matches!(fill, Some(Scalar::Str(name)) if !name.is_empty() && used.insert(name) &&
                    slots.iter().filter(|s| s.props.get("slot")==fill).count()==1)
                {
                    self.push(
                        file,
                        format!("{path}.children[{i}].props.fill"),
                        expected("a unique named slot on this component", format!("{fill:?}")),
                    );
                }
            }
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
        self.props(file, &join(path, "props"), &node.props);
        if primitive == "tabs" {
            self.tabs(file, path, node);
        }
        if primitive == "shell" {
            self.shell(file, path, node);
        }
        let scoped = node.each.is_some() && self.roots.is_some();
        if scoped {
            let name = node.bind.clone().unwrap_or_else(|| "item".to_owned());
            if let Some(roots) = self.roots.as_mut() {
                roots.push(name);
            }
        }
        self.binding(file, path, node, primitive);
        for (i, child) in node.children.iter().enumerate() {
            self.node(file, &format!("{path}.children[{i}]"), child, ids);
        }
        if scoped && let Some(roots) = self.roots.as_mut() {
            roots.pop();
        }
        if node.children.is_empty()
            && holds_itself(self.spec, &node.component).is_none()
            && let Some(component) = self.spec.components.get(&node.component)
        {
            let at = format!("{path}({})", node.component);
            self.body_ids(file, &at, &component.children, ids);
        }
    }

    fn shell(&mut self, file: &Path, path: &str, node: &Node) {
        let navs = self
            .spec
            .children(node)
            .iter()
            .filter(|c| {
                self.spec
                    .components
                    .get(&c.component)
                    .map_or(c.component.as_str(), |x| x.primitive.as_str())
                    == "nav"
            })
            .count();
        if navs != 1 {
            let found = format!("{navs} `nav` children");
            self.push(
                file,
                join(path, "children"),
                expected("exactly one `nav` child", found),
            );
        }
    }

    fn tabs(&mut self, file: &Path, path: &str, node: &Node) {
        let props = self.spec.props(node);
        let listed = self.spec.children(node).iter().any(|c| {
            self.spec
                .components
                .get(&c.component)
                .is_some_and(|x| x.primitive == "tablist")
        });
        let wanted: &[(&str, &str)] = if listed {
            &[("tab", "button")]
        } else {
            &[("tab", "button"), ("tablist", "stack")]
        };
        for &(key, primitive) in wanted {
            let primitives = [primitive];
            let found = match props.get(key) {
                Some(Scalar::Str(name)) => name.as_str(),
                _ => "",
            };
            let ok = self
                .spec
                .components
                .get(found)
                .is_some_and(|c| primitives.contains(&c.primitive.as_str()));
            if !ok {
                let want = format!("a {} component for `{key}`", primitives[0]);
                let found = if found.is_empty() {
                    "none".to_owned()
                } else {
                    format!("`{found}`")
                };
                self.push(
                    file,
                    join(path, &format!("props.{key}")),
                    expected(want, found),
                );
            }
        }
        let children = self.spec.children(node);
        let panels = children.iter().any(|c| {
            self.spec
                .components
                .get(&c.component)
                .map_or(c.component.as_str(), |x| x.primitive.as_str())
                == "panel"
        });
        if !panels {
            let found = format!("{} children", children.len());
            self.push(
                file,
                join(path, "children"),
                expected("one or more panels", found),
            );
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
    ) {
        for (i, node) in nodes.iter().enumerate() {
            let at = format!("{path}.children[{i}]");
            self.id(file, &at, node, ids);
            let cyclic =
                node.children.is_empty() && holds_itself(self.spec, &node.component).is_some();
            let body = if cyclic {
                &[][..]
            } else {
                self.spec.children(node)
            };
            let at = if node.children.is_empty() && !body.is_empty() {
                format!("{at}({})", node.component)
            } else {
                at
            };
            self.body_ids(file, &at, body, ids);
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

/// The chain `name -> … -> name` when a component holds itself through the children it renders.
pub(crate) fn holds_itself(spec: &Spec, name: &str) -> Option<Vec<String>> {
    fn reach(spec: &Spec, nodes: &[Node], target: &str, chain: &mut Vec<String>) -> bool {
        for node in nodes {
            if node.component == target {
                chain.push(target.to_owned());
                return true;
            }
            if reach(spec, &node.children, target, chain) {
                return true;
            }
            let Some(component) = spec.components.get(&node.component) else {
                continue;
            };
            if node.children.is_empty() && !chain.contains(&node.component) {
                chain.push(node.component.clone());
                if reach(spec, &component.children, target, chain) {
                    return true;
                }
                chain.pop();
            }
        }
        false
    }
    let component = spec.components.get(name)?;
    let mut chain = vec![name.to_owned()];
    reach(spec, &component.children, name, &mut chain).then_some(chain)
}

pub fn max_width(query: &str) -> Option<u32> {
    query.strip_prefix("max-width:")?.parse().ok()
}

fn css_expression(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .,%()+-*/".contains(c))
}

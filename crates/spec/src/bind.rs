use indexmap::IndexMap;
use serde_json::Value;

use crate::model::{Action, Node, Props, Scalar, Screen, Spec};

pub const FILTERS: &[&str] = &["date", "number", "fixed", "default"];

const CONTAINERS: &[&str] = &["stack", "list", "grid", "table"];

pub type Scope = IndexMap<String, Value>;

pub const LOCALE: &str = "$locale";
pub const STRINGS_ROOT: &str = "t";

pub fn is_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// A dotted path of names and indexes: `goals.records.0.title`.
pub fn is_path(s: &str) -> bool {
    !s.is_empty()
        && s.split('.')
            .all(|seg| is_name(seg) || (!seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit())))
}

pub fn root_of(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

pub fn lookup<'a>(scope: &'a Scope, path: &str) -> Option<&'a Value> {
    let mut segs = path.split('.');
    let mut value = scope.get(segs.next()?)?;
    for seg in segs {
        value = match value {
            Value::Object(map) => map.get(seg)?,
            Value::Array(items) => items.get(seg.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(value)
}

pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::Bool(true)) => true,
    }
}

pub fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => number_text(n.as_f64().unwrap_or(0.0)),
        _ => String::new(),
    }
}

fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        n.to_string()
    }
}

fn as_number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

const COMMA_DECIMAL: &[&str] = &["hr", "sr", "bs", "sl", "de", "fr", "it", "es", "pt", "nl"];

/// The thousands and decimal separators of a render: `format.thousands` and `format.decimal` of the
/// strings when it sets them, else the locale's habit.
fn separators(scope: &Scope) -> (String, String) {
    let locale = text(scope.get(LOCALE));
    let lang = locale.split(['-', '_']).next().unwrap_or("");
    let (thousands, point) = if COMMA_DECIMAL.contains(&lang) {
        ("\u{202f}", ",")
    } else {
        (",", ".")
    };
    let pick =
        |key: &str, fallback: &str| match lookup(scope, &format!("{STRINGS_ROOT}.format.{key}")) {
            Some(Value::String(s)) => s.clone(),
            _ => fallback.to_owned(),
        };
    (pick("thousands", thousands), pick("decimal", point))
}

fn group(n: f64, decimals: Option<usize>, (thousands, point): &(String, String)) -> String {
    let places = decimals.unwrap_or(2);
    let scale = 10f64.powi(places as i32);
    let rounded = (n.abs() * scale).round() / scale;
    let digits = (rounded.trunc() as u64).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(thousands);
        }
        out.push(c);
    }
    let frac = format!("{:.places$}", rounded.fract());
    let frac = frac.trim_start_matches("0.").trim_start_matches("1.");
    let frac = if decimals.is_none() {
        frac.trim_end_matches('0')
    } else {
        frac
    };
    if !frac.is_empty() && places > 0 {
        out.push_str(point);
        out.push_str(frac);
    }
    if n < 0.0 && rounded > 0.0 {
        out.insert(0, '-');
    }
    out
}

fn apply(filter: &str, value: Option<&Value>, seps: &(String, String)) -> Option<Value> {
    let (name, arg) = match filter.split_once(':') {
        Some((n, a)) => (n.trim(), Some(a.trim())),
        None => (filter.trim(), None),
    };
    match name {
        "date" => {
            let s = text(value);
            let iso = s.len() >= 10
                && s.is_char_boundary(10)
                && s[..10].chars().enumerate().all(|(i, c)| {
                    if i == 4 || i == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }
                });
            Some(Value::String(if iso { s[..10].to_owned() } else { s }))
        }
        "number" => Some(match as_number(value) {
            Some(n) => Value::String(group(n, None, seps)),
            None => Value::String(text(value)),
        }),
        "fixed" => Some(match (as_number(value), arg.and_then(|a| a.parse().ok())) {
            (Some(n), Some(places)) => Value::String(group(n, Some(places), seps)),
            _ => Value::String(text(value)),
        }),
        "default" => {
            if truthy(value) {
                value.cloned()
            } else {
                Some(Value::String(arg.unwrap_or_default().to_owned()))
            }
        }
        _ => value.cloned(),
    }
}

/// The parts of a `{{path | filter}}` expression: its path and its filters.
pub fn parts(expr: &str) -> (&str, Vec<&str>) {
    let mut it = expr.split('|');
    let path = it.next().unwrap_or("").trim();
    (path, it.map(str::trim).collect())
}

/// Replaces every `{{path | filter}}` in `template`; a missing path is empty text.
pub fn interpolate(template: &str, scope: &Scope) -> String {
    let mut out = String::new();
    let mut rest = template;
    let seps = separators(scope);
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let (path, filters) = parts(&after[..end]);
        let mut value = lookup(scope, path).cloned();
        for filter in filters {
            value = apply(filter, value.as_ref(), &seps);
        }
        out.push_str(&text(value.as_ref()));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

pub fn has_template(s: &str) -> bool {
    s.contains("{{")
}

/// The paths a template reads, with the filters of each.
pub fn references(template: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else { break };
        let (path, filters) = parts(&after[..end]);
        out.push((
            path.to_owned(),
            filters.iter().map(|f| (*f).to_owned()).collect(),
        ));
        rest = &after[end + 2..];
    }
    out
}

pub const OPERATORS: &[&str] = &[" == ", " != ", " > ", " < "];

/// The path, operator and literal of a `when` expression; no operator means a bare path.
pub fn condition(expr: &str) -> (&str, Option<(&'static str, &str)>) {
    for op in OPERATORS {
        if let Some((path, rhs)) = expr.split_once(op) {
            return (path.trim(), Some((op.trim(), rhs.trim())));
        }
    }
    (expr.trim(), None)
}

fn literal(rhs: &str) -> Value {
    let quoted = rhs.len() >= 2
        && ((rhs.starts_with('"') && rhs.ends_with('"'))
            || (rhs.starts_with('\'') && rhs.ends_with('\'')));
    if quoted {
        return Value::String(rhs[1..rhs.len() - 1].to_owned());
    }
    match rhs {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "null" => Value::Null,
        _ => rhs
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map_or_else(|| Value::String(rhs.to_owned()), Value::Number),
    }
}

pub fn eval_when(expr: &str, scope: &Scope) -> bool {
    let (path, op) = condition(expr);
    let value = lookup(scope, path);
    let Some((op, rhs)) = op else {
        return truthy(value);
    };
    let rhs = literal(rhs);
    match op {
        "==" => equal(value, &rhs),
        "!=" => !equal(value, &rhs),
        ">" => matches!((as_number(value), as_number(Some(&rhs))), (Some(a), Some(b)) if a > b),
        _ => matches!((as_number(value), as_number(Some(&rhs))), (Some(a), Some(b)) if a < b),
    }
}

fn equal(value: Option<&Value>, rhs: &Value) -> bool {
    match (value, rhs) {
        (None, Value::Null) | (Some(Value::Null), Value::Null) => true,
        (Some(Value::Number(a)), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Some(Value::Bool(a)), Value::Bool(b)) => a == b,
        (Some(v), rhs) => text(Some(v)) == text(Some(rhs)),
        (None, _) => false,
    }
}

fn interpolate_value(value: &Value, scope: &Scope) -> Value {
    match value {
        Value::String(s) if has_template(s) => Value::String(interpolate(s, scope)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| interpolate_value(v, scope)).collect())
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), interpolate_value(v, scope)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn interpolate_props(props: &Props, scope: &Scope) -> Props {
    props
        .iter()
        .map(|(k, v)| {
            let v = match v {
                Scalar::Str(s) if has_template(s) => Scalar::Str(interpolate(s, scope)),
                other => other.clone(),
            };
            (k.clone(), v)
        })
        .collect()
}

pub fn interpolate_action(action: &Action, scope: &Scope) -> Action {
    let mut out = action.clone();
    out.navigate = out.navigate.map(|s| interpolate(&s, scope));
    out.params = interpolate_props(&out.params, scope);
    out.open = out.open.map(|s| interpolate(&s, scope));
    if let Some(post) = out.post.as_mut() {
        post.url = interpolate(&post.url, scope);
        post.body = post.body.as_ref().map(|b| interpolate_value(b, scope));
    }
    out.then = out.then.as_ref().map(|t| interpolate_value(t, scope));
    out.set = interpolate_props(&out.set, scope);
    out
}

/// The data of a screen as it renders offline: each source's fixture, null when it has none.
pub fn fixture_scope(spec: &Spec, screen: &Screen) -> Scope {
    let mut scope: Scope = screen
        .data
        .iter()
        .map(|(name, source)| {
            let value = source
                .fixture
                .as_ref()
                .and_then(|f| spec.fixtures.get(f))
                .cloned()
                .unwrap_or(Value::Null);
            (name.clone(), value)
        })
        .collect();
    if let Some(locale) = spec.active_locale() {
        scope.insert(LOCALE.to_owned(), Value::String(locale.to_owned()));
        scope.insert(STRINGS_ROOT.to_owned(), spec.strings[locale].clone());
    }
    scope
}

/// The nodes of a screen with `each`, `when` and `{{...}}` resolved against `scope`, and the children
/// of components written out, so a renderer sees only concrete nodes.
pub fn expand(spec: &Spec, screen_name: &str, nodes: &[Node], scope: &Scope) -> Vec<Node> {
    let mut out = Vec::new();
    expand_into(spec, screen_name, nodes, scope, &mut out);
    out
}

fn primitive<'a>(spec: &'a Spec, node: &'a Node) -> &'a str {
    spec.components
        .get(&node.component)
        .map_or(node.component.as_str(), |c| c.primitive.as_str())
}

fn expand_into(spec: &Spec, screen: &str, nodes: &[Node], scope: &Scope, out: &mut Vec<Node>) {
    for node in nodes {
        match &node.each {
            Some(path) if !CONTAINERS.contains(&primitive(spec, node)) => {
                for (i, inner) in items(path, node, scope).into_iter().enumerate() {
                    let scope = with_item(scope, inner, i);
                    one(spec, screen, node, &scope, true, out);
                }
            }
            _ => one(spec, screen, node, scope, false, out),
        }
    }
}

fn items(path: &str, node: &Node, scope: &Scope) -> Vec<(String, Value)> {
    let name = node.bind.clone().unwrap_or_else(|| "item".to_owned());
    match lookup(scope, path) {
        Some(Value::Array(items)) => items.iter().map(|v| (name.clone(), v.clone())).collect(),
        _ => Vec::new(),
    }
}

fn with_item(scope: &Scope, (name, value): (String, Value), index: usize) -> Scope {
    let mut scope = scope.clone();
    scope.insert(name, value);
    scope.insert("index".to_owned(), Value::from(index));
    scope
}

fn one(spec: &Spec, screen: &str, node: &Node, scope: &Scope, repeated: bool, out: &mut Vec<Node>) {
    if node.when.as_ref().is_some_and(|w| !eval_when(w, scope)) {
        return;
    }
    let mut children = Vec::new();
    let slotted: Vec<Node>;
    let template = if node.children.iter().any(|n| n.props.contains_key("fill")) {
        slotted = spec
            .components
            .get(&node.component)
            .into_iter()
            .flat_map(|c| &c.children)
            .map(|child| {
                child
                    .props
                    .get("slot")
                    .and_then(|slot| {
                        node.children
                            .iter()
                            .find(|n| n.props.get("fill") == Some(slot))
                    })
                    .unwrap_or(child)
                    .clone()
            })
            .collect();
        slotted.as_slice()
    } else {
        spec.children(node)
    };
    match (&node.each, repeated) {
        (Some(path), false) => {
            for (i, inner) in items(path, node, scope).into_iter().enumerate() {
                let scope = with_item(scope, inner, i);
                expand_into(spec, screen, template, &scope, &mut children);
            }
        }
        _ => expand_into(spec, screen, template, scope, &mut children),
    }
    let action = node.action.as_ref().map(|a| interpolate_action(a, scope));
    let selected = action
        .as_ref()
        .and_then(|a| a.navigate.as_deref())
        .is_some_and(|s| s == screen)
        && node.state.is_none()
        && spec
            .components
            .get(&node.component)
            .is_some_and(|c| c.states.contains_key("selected"));
    let mut props = interpolate_props(&node.props, scope);
    if primitive(spec, node) == "chart" {
        let merged = spec.props(node);
        let text_of = |k: &str| match merged.get(k) {
            Some(Scalar::Str(s)) => Some(s.as_str()),
            _ => None,
        };
        let points = chart_points(scope, text_of("series"), text_of("x"), text_of("y"));
        props.insert("points".to_owned(), Scalar::Str(points.to_string()));
    }
    out.push(Node {
        id: node.id.as_ref().map(|i| interpolate(i, scope)),
        component: node.component.clone(),
        each: None,
        bind: None,
        when: None,
        action,
        variant: node.variant.clone(),
        state: if selected {
            Some("selected".to_owned())
        } else {
            node.state.clone()
        },
        text: node.text.as_ref().map(|t| interpolate(t, scope)),
        props,
        children,
    });
}

/// A value inside a JSON value by a dotted path, as `lookup` does inside a scope.
pub fn value_at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut value = value;
    for seg in path.split('.') {
        value = match value {
            Value::Object(map) => map.get(seg)?,
            Value::Array(items) => items.get(seg.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(value)
}

/// The points of a chart as `[[x, y], ...]`: x as text, y as a number; points without a number are left out.
pub fn chart_points(
    scope: &Scope,
    series: Option<&str>,
    x: Option<&str>,
    y: Option<&str>,
) -> Value {
    let Some(Value::Array(points)) = series.and_then(|s| lookup(scope, s)) else {
        return Value::Array(Vec::new());
    };
    let out = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let yv = as_number(y.and_then(|y| value_at(p, y)).or(Some(p)))?;
            let xv = x
                .and_then(|x| value_at(p, x))
                .map_or_else(|| i.to_string(), |v| text(Some(v)));
            Some(Value::Array(vec![Value::String(xv), Value::from(yv)]))
        })
        .collect();
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scope() -> Scope {
        let mut s = Scope::new();
        s.insert(
            "goals".into(),
            json!({"records": [{"id": 1, "title": "A", "status": "done", "n": 1234567.5},
                               {"id": 2, "title": null, "status": "open", "n": 3}]}),
        );
        s
    }

    #[test]
    fn paths_resolve_names_and_indexes() {
        let s = scope();
        assert_eq!(text(lookup(&s, "goals.records.0.title")), "A");
        assert!(lookup(&s, "goals.records.9.title").is_none());
        assert!(is_path("goals.records.0.title"));
        assert!(!is_path("goals..x"));
        assert!(!is_path("a b"));
    }

    #[test]
    fn interpolation_applies_filters_in_order() {
        let s = scope();
        assert_eq!(
            interpolate("{{goals.records.0.n | number}}", &s),
            "1,234,567.5"
        );
        assert_eq!(
            interpolate("{{goals.records.1.title | default:Untitled}}", &s),
            "Untitled"
        );
        assert_eq!(interpolate("x {{nope}} y", &s), "x  y");
        let mut s = scope();
        s.insert("t".into(), json!("2026-09-01T18:00:00Z"));
        assert_eq!(interpolate("{{t | date}}", &s), "2026-09-01");
    }

    #[test]
    fn when_compares_text_numbers_and_truth() {
        let s = scope();
        assert!(eval_when("goals.records.0.status == done", &s));
        assert!(eval_when("goals.records.0.status != open", &s));
        assert!(eval_when("goals.records.0.n > 10", &s));
        assert!(!eval_when("goals.records.1.n > 10", &s));
        assert!(eval_when("goals.records.1.n < 10", &s));
        assert!(eval_when("goals.records", &s));
        assert!(!eval_when("goals.records.1.title", &s));
        assert!(eval_when("goals.records.1.title == null", &s));
    }

    fn spec() -> Spec {
        crate::io::from_value(json!({
            "name": "t",
            "breakpoints": {"d": {"width": 100, "height": 100}},
            "themes": {},
            "components": {
                "row": {"primitive": "stack"},
                "label": {"primitive": "text", "states": {"selected": {}}}
            },
            "screens": {"home": {"title": "h", "body": []}}
        }))
        .unwrap()
    }

    fn node(component: &str, text: &str) -> Node {
        Node {
            component: component.into(),
            text: Some(text.into()),
            ..Node::default()
        }
    }

    #[test]
    fn each_on_a_leaf_repeats_the_node_and_on_a_container_its_children() {
        let spec = spec();
        let s = scope();
        let leaf = Node {
            each: Some("goals.records".into()),
            when: Some("item.status != done".into()),
            ..node("label", "{{index}} {{item.id}}")
        };
        let out = expand(&spec, "home", &[leaf], &s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text.as_deref(), Some("1 2"));
        let container = Node {
            each: Some("goals.records".into()),
            children: vec![node("label", "{{item.id}}")],
            ..node("row", "")
        };
        let out = expand(&spec, "home", &[container], &s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].children.len(), 2);
        assert_eq!(out[0].children[1].text.as_deref(), Some("2"));
    }

    #[test]
    fn navigating_to_the_current_screen_selects_the_node() {
        let spec = spec();
        let here = Node {
            action: Some(Action {
                navigate: Some("home".into()),
                ..Action::default()
            }),
            ..node("label", "Home")
        };
        let out = expand(&spec, "home", &[here], &Scope::new());
        assert_eq!(out[0].state.as_deref(), Some("selected"));
    }

    #[test]
    fn numbers_follow_the_locale() {
        let mut s = Scope::new();
        s.insert("n".into(), json!(12345.6));
        s.insert("m".into(), json!(2500));
        assert_eq!(
            interpolate("{{n | number}} {{n | fixed:1}} {{m | fixed:0}}", &s),
            "12,345.6 12,345.6 2,500"
        );
        s.insert(LOCALE.into(), json!("hr"));
        s.insert(STRINGS_ROOT.into(), json!({"format": {"decimal": "."}}));
        assert_eq!(interpolate("{{n | fixed:1}}", &s), "12\u{202f}345.6");
        s.shift_remove(STRINGS_ROOT);
        assert_eq!(
            interpolate(
                "{{n | number}} {{n | fixed:2}} {{m | fixed:0}} {{m | number}}",
                &s
            ),
            "12\u{202f}345,6 12\u{202f}345,60 2\u{202f}500 2\u{202f}500"
        );
        s.insert("z".into(), json!(-0.05));
        assert_eq!(interpolate("{{z | fixed:2}}", &s), "-0,05");
    }

    #[test]
    fn strings_come_from_the_active_locale() {
        let mut spec = spec();
        spec.strings
            .insert("en".into(), json!({"a": {"b": "Hull"}}));
        spec.strings
            .insert("hr".into(), json!({"a": {"b": "Trup"}}));
        let screen = spec.screens["home"].clone();
        assert_eq!(
            interpolate("{{t.a.b}}", &fixture_scope(&spec, &screen)),
            "Hull"
        );
        spec.locale = Some("hr".into());
        assert_eq!(
            interpolate("{{t.a.b}}", &fixture_scope(&spec, &screen)),
            "Trup"
        );
        spec.locale = Some("xx".into());
        assert_eq!(spec.active_locale(), Some("en"));
    }
}

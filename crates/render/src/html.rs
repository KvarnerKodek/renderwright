use std::borrow::Cow;
use std::fmt::Write;

use indexmap::IndexMap;
use renderwright_spec::{Component, ICONS, Node, Props, Scalar, Spec, token_ref};

use crate::css::{self, block, count, declarations};
use crate::matrix::{Cell, Target};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("no {kind} `{name}` in the spec")]
pub struct Error {
    pub kind: &'static str,
    pub name: String,
}

const MAX_EXPANDED_NODES: usize = 50_000;
const MAX_TREE_DEPTH: usize = 64;

fn unknown(kind: &'static str, name: &str) -> Error {
    Error {
        kind,
        name: name.to_owned(),
    }
}

fn safe_href(url: &str) -> bool {
    let trimmed = url.trim_matches(|c: char| c.is_ascii_control() || c.is_whitespace());
    if trimmed.is_empty() || trimmed.starts_with("//") {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
    {
        return true;
    }
    !trimmed
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|head| head.contains(':'))
}

fn safe_src(url: &str) -> bool {
    let trimmed = url.trim_matches(|c: char| c.is_ascii_control() || c.is_whitespace());
    if trimmed.is_empty() || trimmed.starts_with("//") {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("data:image/png;")
        || lower.starts_with("data:image/jpeg;")
        || lower.starts_with("data:image/webp;")
        || lower.starts_with("data:image/gif;")
        || lower.starts_with("data:image/avif;")
    {
        return true;
    }
    !trimmed
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|head| head.contains(':'))
}

/// The standalone HTML document for one cell of a valid spec.
pub fn html(spec: &Spec, cell: &Cell) -> Result<String, Error> {
    let theme = spec
        .theme(&cell.theme)
        .ok_or_else(|| unknown("theme", &cell.theme))?;
    let breakpoint = spec
        .breakpoints
        .get(&cell.breakpoint)
        .ok_or_else(|| unknown("breakpoint", &cell.breakpoint))?;
    let (title, body_attrs, nodes) = match &cell.target {
        Target::Screen(name) => {
            let screen = spec
                .screens
                .get(name)
                .ok_or_else(|| unknown("screen", name))?;
            let attrs = format!(" data-rw-screen=\"{}\"", esc(name));
            (
                screen.title.as_str(),
                attrs,
                Cow::Borrowed(&screen.body[..]),
            )
        }
        Target::Component {
            name,
            variant,
            state,
        } => {
            let component = spec
                .components
                .get(name)
                .ok_or_else(|| unknown("component", name))?;
            for (kind, choice, options) in [
                ("variant", variant, &component.variants),
                ("state", state, &component.states),
            ] {
                if let Some(choice) = choice.as_ref().filter(|c| !options.contains_key(*c)) {
                    return Err(unknown(kind, choice));
                }
            }
            let node = Node {
                id: None,
                component: name.clone(),
                variant: variant.clone(),
                state: state.clone(),
                text: component.children.is_empty().then(|| name.clone()),
                select: None,
                props: Props::new(),
                at: Default::default(),
                children: Vec::new(),
            };
            (name.as_str(), String::new(), Cow::Owned(vec![node]))
        }
    };

    let body_attrs = match &spec.page {
        Some(page) => format!("{body_attrs} data-rw-component=\"{}\"", esc(page)),
        None => body_attrs,
    };
    let mut out = format!(
        "<!doctype html>\n<html lang=\"en\" data-rw-theme=\"{}\" data-rw-breakpoint=\"{}\">\n\
         <head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width={}\">\n\
         <title>{}</title>\n<style>\n{}\n{}",
        esc(&cell.theme),
        esc(&cell.breakpoint),
        breakpoint.width,
        esc(title),
        css::theme_rule(&theme),
        css::BASE,
    );
    let bands = bands(spec);
    for (name, component) in &spec.components {
        component_rules(&mut out, &bands, name, component);
    }
    let mut body = Body {
        bands: &bands,
        rules: String::new(),
        html: String::new(),
        next: 0,
        header: false,
    };
    for node in nodes.iter() {
        node_html(&mut body, spec, node, 0)?;
        body.html.push('\n');
    }
    write!(
        out,
        "{}</style>\n</head>\n<body{body_attrs}>\n{}</body>\n</html>\n",
        body.rules, body.html
    )
    .unwrap();
    Ok(out)
}

/// Each breakpoint in width order with the media query of its band, `None` when unbounded.
fn bands(spec: &Spec) -> Vec<(&str, Option<String>)> {
    let mut sorted: Vec<_> = spec.breakpoints.iter().collect();
    sorted.sort_by_key(|(_, b)| b.width);
    (0..sorted.len())
        .map(|i| {
            let min = (i > 0).then(|| format!("(min-width:{}px)", sorted[i].1.width));
            let max = sorted
                .get(i + 1)
                .map(|(_, b)| format!("(max-width:{}.98px)", b.width.saturating_sub(1)));
            let query: Vec<_> = min.into_iter().chain(max).collect();
            let media = (!query.is_empty()).then(|| format!("@media {}", query.join(" and ")));
            (sorted[i].0.as_str(), media)
        })
        .collect()
}

/// A `direction` on a table row lays it out as a flex box, so its cells can stack.
fn rule(out: &mut String, primitive: &str, selector: &str, props: &Props) {
    let flex = primitive == "row" && props.contains_key("direction");
    let decls: Vec<_> = flex
        .then(|| ("display", "flex".to_owned()))
        .into_iter()
        .chain(props.iter().flat_map(|(k, v)| declarations(k, v)))
        .collect();
    if !decls.is_empty() {
        writeln!(out, "{selector}{{{}}}", block(&decls)).unwrap();
    }
}

fn at_rules(
    out: &mut String,
    bands: &[(&str, Option<String>)],
    primitive: &str,
    selector: &str,
    at: &IndexMap<String, Props>,
) {
    for (name, media) in bands {
        let Some(props) = at.get(*name) else { continue };
        match media {
            Some(media) => {
                let mut inner = String::new();
                rule(&mut inner, primitive, selector, props);
                if !inner.is_empty() {
                    writeln!(out, "{media}{{{}}}", inner.trim_end()).unwrap();
                }
            }
            None => rule(out, primitive, selector, props),
        }
    }
}

struct Body<'a> {
    bands: &'a [(&'a str, Option<String>)],
    rules: String,
    html: String,
    next: usize,
    /// Whether the row being rendered is a header row.
    header: bool,
}

fn flag(props: &Props, key: &str) -> bool {
    props.get(key) == Some(&Scalar::Bool(true))
}

fn component_rules(
    out: &mut String,
    bands: &[(&str, Option<String>)],
    name: &str,
    component: &Component,
) {
    let base = format!("[data-rw-component={}]", css::string(name));
    let layers = std::iter::once((base.clone(), &component.props))
        .chain(
            component
                .variants
                .iter()
                .map(|(v, props)| (format!("{base}[data-rw-variant={}]", css::string(v)), props)),
        )
        .chain(
            component
                .states
                .iter()
                .map(|(s, props)| (format!("{base}[data-rw-state={}]", css::string(s)), props)),
        )
        .chain(component.variant_states.iter().flat_map(|(v, states)| {
            let base = &base;
            states.iter().map(move |(s, props)| {
                let (v, s) = (css::string(v), css::string(s));
                (
                    format!("{base}[data-rw-variant={v}][data-rw-state={s}]"),
                    props,
                )
            })
        }));
    for (selector, props) in layers {
        rule(out, &component.primitive, &selector, props);
    }
    at_rules(out, bands, &component.primitive, &base, &component.at);
}

fn node_html(body: &mut Body, spec: &Spec, node: &Node, depth: usize) -> Result<(), Error> {
    if depth > MAX_TREE_DEPTH || body.next >= MAX_EXPANDED_NODES {
        return Err(Error {
            kind: "bounded tree",
            name: format!("exceeds {MAX_EXPANDED_NODES} nodes or {MAX_TREE_DEPTH} levels"),
        });
    }
    let index = body.next;
    body.next += 1;
    let props = spec.props(node);
    let primitive = spec
        .components
        .get(&node.component)
        .map_or(node.component.as_str(), |c| c.primitive.as_str());

    let attr = |key: &str| props.get(key).map(scalar);
    let tag = match primitive {
        "text" => "p",
        "heading" => {
            match props
                .get("level")
                .and_then(|l| count("level", l))
                .unwrap_or(2)
            {
                1 => "h1",
                3 => "h3",
                4 => "h4",
                5 => "h5",
                6 => "h6",
                _ => "h2",
            }
        }
        "button" if props.contains_key("href") => "a",
        "button" => "button",
        "link" => "a",
        "input" => "input",
        "card" => "article",
        "media" if spec.children(node).is_empty() => "img",
        "media" => "div",
        "nav" => "nav",
        "badge" | "icon" => "span",
        "table" => "table",
        "row" => "tr",
        "cell" if body.header || flag(&props, "header") => "th",
        "cell" => "td",
        "tab" => "button",
        "code" => "pre",
        "select" => "select",
        "textarea" => "textarea",
        "checkbox" | "switch" => "label",
        _ => "div",
    };
    write!(body.html, "<{tag}").unwrap();
    let mut attrs: Vec<(&str, String)> = vec![
        ("data-rw-component", node.component.clone()),
        ("data-rw-primitive", primitive.to_owned()),
    ];
    let optional = [
        ("data-rw-id", node.id.clone()),
        ("data-rw-variant", node.variant.clone()),
        ("data-rw-state", node.state.clone()),
    ];
    attrs.extend(optional.into_iter().filter_map(|(k, v)| Some((k, v?))));
    if !node.at.is_empty() {
        let at = format!("n{index}");
        let mut selector = format!("[data-rw-at={}]", css::string(&at));
        for (name, value) in [("variant", &node.variant), ("state", &node.state)] {
            if let Some(value) = value {
                write!(selector, "[data-rw-{name}={}]", css::string(value)).unwrap();
            }
        }
        rule(&mut body.rules, primitive, &selector, &node.props);
        at_rules(&mut body.rules, body.bands, primitive, &selector, &node.at);
        attrs.push(("data-rw-at", at));
    }
    let tokens: serde_json::Map<_, _> = props
        .iter()
        .filter_map(|(k, v)| match v {
            Scalar::Str(s) => Some((k.clone(), token_ref(s)?.into())),
            _ => None,
        })
        .collect();
    if !tokens.is_empty() {
        attrs.push((
            "data-rw-tokens",
            serde_json::Value::Object(tokens).to_string(),
        ));
    }
    let named = |names: &[(&'static str, &'static str)]| {
        names
            .iter()
            .filter_map(|(attr_name, prop)| Some((*attr_name, attr(prop)?)))
            .collect::<Vec<_>>()
    };
    match primitive {
        "button" if tag == "button" => {
            attrs.push(("type", "button".to_owned()));
            attrs.extend(named(&[("aria-label", "label")]));
            attrs.extend(control_flags(&props));
        }
        "cell" if tag == "th" => {
            let scope = if body.header { "col" } else { "row" };
            attrs.push(("scope", scope.to_owned()));
        }
        "tabs" => attrs.push(("role", "tablist".to_owned())),
        "tab" => attrs.extend([
            ("type", "button".to_owned()),
            ("role", "tab".to_owned()),
            ("aria-selected", flag(&props, "active").to_string()),
        ]),
        "icon" => {
            attrs.extend(attr("icon").map(|name| ("data-rw-icon", name)));
            match attr("label") {
                Some(label) => attrs.extend([("role", "img".to_owned()), ("aria-label", label)]),
                None => attrs.push(("aria-hidden", "true".to_owned())),
            }
        }
        "progress" => {
            attrs.extend([
                ("role", "progressbar".to_owned()),
                ("aria-valuemin", "0".to_owned()),
                ("aria-valuemax", "100".to_owned()),
            ]);
            if let Some(value) = props.get("value") {
                attrs.push(("aria-valuenow", scalar(value)));
            }
        }
        "button" | "link" => {
            if let Some(href) = attr("href").filter(|u| safe_href(u)) {
                attrs.push(("href", href));
            }
            attrs.extend(named(&[("aria-label", "label")]));
            if flag(&props, "disabled") {
                attrs.push(("aria-disabled", "true".to_owned()));
            }
        }
        "input" => {
            attrs.extend(named(&[
                ("type", "type"),
                ("name", "name"),
                ("placeholder", "placeholder"),
                ("aria-label", "label"),
            ]));
            attrs.extend(node.text.clone().map(|t| ("value", t)));
            attrs.extend(control_flags(&props));
        }
        "select" | "textarea" => {
            attrs.extend(named(&[
                ("name", "name"),
                ("placeholder", "placeholder"),
                ("aria-label", "label"),
            ]));
            attrs.extend(control_flags(&props));
        }
        "modal" => {
            attrs.extend([
                ("role", "dialog".to_owned()),
                ("aria-modal", "true".to_owned()),
            ]);
            attrs.extend(named(&[("aria-label", "label")]));
        }
        _ => {}
    }
    let mut image = Vec::new();
    if primitive == "media" {
        if let Some(src) = attr("src").filter(|u| safe_src(u)) {
            image.push(("src", src));
        }
        let alt = attr("alt")
            .or_else(|| node.text.clone())
            .unwrap_or_default();
        image.push(("alt", alt));
    }
    let overlay = tag == "div" && primitive == "media";
    if !overlay {
        attrs.append(&mut image);
    }
    let row_flex = primitive == "row" && node.props.contains_key("direction");
    let style: Vec<_> = row_flex
        .then(|| ("display", "flex".to_owned()))
        .into_iter()
        .chain(node.props.iter().flat_map(|(k, v)| declarations(k, v)))
        .collect();
    if !style.is_empty() && node.at.is_empty() {
        attrs.push(("style", block(&style)));
    }
    for (name, value) in attrs {
        write!(body.html, " {name}=\"{}\"", esc(&value)).unwrap();
    }
    body.html.push('>');
    if matches!(tag, "input" | "img") {
        return Ok(());
    }
    if tag == "label" {
        let mut input = vec![("type", "checkbox".to_owned())];
        if primitive == "switch" {
            input.push(("role", "switch".to_owned()));
        }
        input.extend(named(&[("name", "name")]));
        if flag(&props, "checked") {
            input.push(("checked", String::new()));
        }
        input.extend(control_flags(&props));
        body.html.push_str("<input");
        for (name, value) in input {
            write!(body.html, " {name}=\"{}\"", esc(&value)).unwrap();
        }
        body.html.push('>');
    }
    if overlay {
        body.html.push_str("<img");
        for (name, value) in image {
            write!(body.html, " {name}=\"{}\"", esc(&value)).unwrap();
        }
        body.html.push_str("><div data-rw-overlay>");
    } else if primitive == "code" {
        let text = node.text.as_deref().unwrap_or_default();
        write!(body.html, "<code>{}</code>", esc(text)).unwrap();
    } else if primitive == "icon" {
        body.html.push_str(&icon(&attr("icon").unwrap_or_default()));
    } else if primitive == "select" {
        let shown = node.text.clone().or_else(|| attr("placeholder"));
        write!(
            body.html,
            "<option>{}</option>",
            esc(&shown.unwrap_or_default())
        )
        .unwrap();
    } else if primitive == "progress" {
        let value = props
            .get("value")
            .and_then(|v| count("value", v))
            .unwrap_or(0);
        write!(
            body.html,
            "<div data-rw-fill style=\"width:{value}%\"></div>"
        )
        .unwrap();
    } else if let Some(text) = &node.text {
        body.html.push_str(&esc(text));
    }
    let children = spec.children(node);
    let header = body.header;
    body.header = primitive == "row" && flag(&props, "header");
    if primitive == "table" {
        let head = children
            .iter()
            .position(|row| !flag(&spec.props(row), "header"))
            .unwrap_or(children.len());
        for (group, rows) in [("thead", &children[..head]), ("tbody", &children[head..])] {
            if !rows.is_empty() {
                write!(body.html, "<{group}>").unwrap();
                for row in rows {
                    node_html(body, spec, row, depth + 1)?;
                }
                write!(body.html, "</{group}>").unwrap();
            }
        }
    } else {
        for child in children.iter() {
            node_html(body, spec, child, depth + 1)?;
        }
    }
    body.header = header;
    if overlay {
        body.html.push_str("</div>");
    }
    write!(body.html, "</{tag}>").unwrap();
    Ok(())
}

/// A form control's `disabled` and `aria-invalid` attributes, from its flags.
fn control_flags(props: &Props) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if flag(props, "disabled") {
        out.push(("disabled", String::new()));
    }
    if flag(props, "error") {
        out.push(("aria-invalid", "true".to_owned()));
    }
    out
}

/// The inline `<svg>` of a vendored Tabler icon, drawn in the current colour.
fn icon(name: &str) -> String {
    let markup = ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, m)| m);
    let paint = if name.ends_with("-filled") {
        "fill=\"currentColor\""
    } else {
        "fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" \
         stroke-linecap=\"round\" stroke-linejoin=\"round\""
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" {paint}>{markup}</svg>"
    )
}

fn scalar(value: &Scalar) -> String {
    match value {
        Scalar::Bool(b) => b.to_string(),
        Scalar::Int(i) => i.to_string(),
        Scalar::Float(f) => f.to_string(),
        Scalar::Str(s) => s.clone(),
    }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

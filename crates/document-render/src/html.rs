use std::borrow::Cow;
use std::fmt::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use renderwright_spec::bind::{expand, fixture_scope, interpolate};
use renderwright_spec::{
    Component, Node, Props, Scalar, Spec, VOID_PRIMITIVES, max_width, token_ref,
};

use crate::css::{self, block, count, declarations};
use crate::matrix::{Cell, Target};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("no {kind} `{name}` in the spec")]
pub struct Error {
    pub kind: &'static str,
    pub name: String,
}

fn unknown(kind: &'static str, name: &str) -> Error {
    Error {
        kind,
        name: name.to_owned(),
    }
}

/// The sheets a cell prints on: the screen's `pages`, one for a component.
pub fn pages(spec: &Spec, cell: &Cell) -> u32 {
    match &cell.target {
        Target::Screen(name) => spec.screens.get(name).map_or(1, |s| s.pages),
        Target::Component { .. } => 1,
    }
}

fn resolve_target<'a>(
    spec: &'a Spec,
    target: &Target,
) -> Result<(String, String, Cow<'a, [Node]>, u32), Error> {
    match target {
        Target::Screen(name) => {
            let screen = spec
                .screens
                .get(name)
                .ok_or_else(|| unknown("screen", name))?;
            let attrs = format!(" data-rw-screen=\"{}\"", esc(name));
            let scope = fixture_scope(spec, screen);
            let nodes = expand(spec, name, &screen.body, &scope);
            Ok((
                interpolate(&screen.title, &scope),
                attrs,
                Cow::<[Node]>::Owned(nodes),
                screen.pages,
            ))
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
                component: name.clone(),
                variant: variant.clone(),
                state: state.clone(),
                text: component.children.is_empty().then(|| name.clone()),
                ..Node::default()
            };
            Ok((name.clone(), String::new(), Cow::Owned(vec![node]), 1))
        }
    }
}

fn push_component_styles(out: &mut String, spec: &Spec) {
    for (name, component) in &spec.components {
        component_rules(out, name, component);
    }
    responsive_rules(out, spec);
    if spec.components.values().any(|c| c.primitive == "shell") {
        out.push_str(css::SHELL_NARROW);
    }
}

/// The complete stylesheet (theme tokens, base resets, component and responsive rules) for one theme.
pub fn stylesheet(spec: &Spec, theme_name: &str) -> Result<String, Error> {
    let theme = spec
        .themes
        .get(theme_name)
        .ok_or_else(|| unknown("theme", theme_name))?;
    let mut out = format!("{}\n{}", css::theme_rule(theme), css::BASE);
    push_component_styles(&mut out, spec);
    Ok(out)
}

/// The embeddable HTML body fragment for one cell without document or style wrappers.
pub fn fragment(spec: &Spec, cell: &Cell) -> Result<String, Error> {
    if !spec.themes.contains_key(&cell.theme) {
        return Err(unknown("theme", &cell.theme));
    }
    if !spec.breakpoints.contains_key(&cell.breakpoint) {
        return Err(unknown("breakpoint", &cell.breakpoint));
    }
    let (_, _, nodes, _) = resolve_target(spec, &cell.target)?;
    let mut out = String::new();
    for node in nodes.iter() {
        node_html(&mut out, spec, node);
        out.push('\n');
    }
    if out.contains("data-rw-primitive=\"tabs\"") {
        out.push_str(TABS_SCRIPT);
    }
    if out.contains("data-rw-primitive=\"reveal\"") {
        out.push_str(REVEAL_SCRIPT);
    }
    Ok(out)
}

/// The standalone HTML document for one cell of a valid spec.
pub fn html(spec: &Spec, cell: &Cell) -> Result<String, Error> {
    let theme = spec
        .themes
        .get(&cell.theme)
        .ok_or_else(|| unknown("theme", &cell.theme))?;
    let breakpoint = spec
        .breakpoints
        .get(&cell.breakpoint)
        .ok_or_else(|| unknown("breakpoint", &cell.breakpoint))?;
    let (title, body_attrs, nodes, pages) = resolve_target(spec, &cell.target)?;

    let body_attrs = match &spec.page {
        Some(page) => format!("{body_attrs} data-rw-component=\"{}\"", esc(page)),
        None => body_attrs,
    };
    let mut out = format!(
        "<!doctype html>\n<html lang=\"{}\" data-rw-theme=\"{}\" data-rw-breakpoint=\"{}\">\n\
         <head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"{}\">\n\
         <title>{}</title>\n<style>\n{}\n{}",
        esc(spec.active_locale().unwrap_or("en")),
        esc(&cell.theme),
        esc(&cell.breakpoint),
        if breakpoint.fluid {
            "width=device-width,initial-scale=1".to_owned()
        } else {
            format!("width={}", breakpoint.width)
        },
        esc(&title),
        css::theme_rule(theme),
        css::BASE,
    );
    push_component_styles(&mut out, spec);
    if breakpoint.paper {
        let (w, h) = (breakpoint.width, breakpoint.height);
        let total = h * pages;
        writeln!(
            out,
            "@page{{size:{w}px {h}px;margin:0}}\nhtml{{-webkit-print-color-adjust:exact;print-color-adjust:exact}}\n\
             @media print{{html,body{{width:{w}px;height:{total}px;overflow:clip}}}}"
        )
        .unwrap();
    }
    write!(out, "</style>\n</head>\n<body{body_attrs}>\n").unwrap();
    let body = out.len();
    for node in nodes.iter() {
        node_html(&mut out, spec, node);
        out.push('\n');
    }
    if out[body..].contains("data-rw-primitive=\"tabs\"") {
        out.push_str(TABS_SCRIPT);
    }
    if out[body..].contains("data-rw-primitive=\"reveal\"") {
        out.push_str(REVEAL_SCRIPT);
    }
    out.push_str("</body>\n</html>\n");
    Ok(out)
}

const TABS_SCRIPT: &str = "<script>\
document.querySelectorAll('[data-rw-primitive=tabs]').forEach(t=>{\
const b=[...t.querySelectorAll(':scope>[role=tablist]>[role=tab]')],p=[...t.querySelectorAll(':scope>[role=tabpanel]')];\
b.forEach((x,i)=>x.addEventListener('click',()=>b.forEach((y,j)=>{\
y.setAttribute('aria-selected',j==i);\
j==i?y.setAttribute('data-rw-state','selected'):y.removeAttribute('data-rw-state');\
p[j].hidden=j!=i})))})\
</script>\n";

const REVEAL_SCRIPT: &str = "<script>\
document.querySelectorAll('[data-rw-primitive=reveal]').forEach(r=>{\
const own=e=>e.closest('[data-rw-primitive=reveal]')===r;\
const show=n=>{r.querySelectorAll('[data-rw-name]').forEach(p=>{if(own(p))p.hidden=p.dataset.rwName!==n});\
r.querySelectorAll('[data-rw-shows]').forEach(t=>{if(!own(t))return;const on=t.dataset.rwShows===n;\
on?t.setAttribute('data-rw-state','selected'):t.removeAttribute('data-rw-state');t.setAttribute('aria-pressed',on)})};\
r.querySelectorAll('[data-rw-shows]').forEach(t=>{if(!own(t))return;\
t.addEventListener('click',()=>show(t.dataset.rwShows));\
t.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();show(t.dataset.rwShows)}})});\
show(r.dataset.rwInitial||'')})\
</script>\n";

pub(crate) fn component_rules(out: &mut String, name: &str, component: &Component) {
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
        let decls: Vec<_> = props.iter().flat_map(|(k, v)| declarations(k, v)).collect();
        if !decls.is_empty() {
            writeln!(out, "{selector}{{{}}}", block(&decls)).unwrap();
        }
    }
    if component.props.contains_key("duration") {
        writeln!(
            out,
            "@media (prefers-reduced-motion:reduce){{{base}{{transition-duration:0s}}}}"
        )
        .unwrap();
    }
    for (state, pseudo) in [
        ("hover", ":hover"),
        ("focus", ":focus-visible"),
        ("pressed", ":active"),
    ] {
        if let Some(props) = component.states.get(state) {
            let decls: Vec<_> = props.iter().flat_map(|(k, v)| declarations(k, v)).collect();
            writeln!(
                out,
                "{base}:where(:not(:disabled):not([data-rw-state]){pseudo}){{{}}}",
                block(&decls)
            )
            .unwrap();
        }
    }
}

pub(crate) fn responsive_rules(out: &mut String, spec: &Spec) {
    let mut queries: Vec<(u32, &str)> = spec
        .components
        .values()
        .flat_map(|c| c.at.keys())
        .filter_map(|q| {
            Some((
                max_width(q.strip_prefix("container:").unwrap_or(q))?,
                q.as_str(),
            ))
        })
        .collect();
    queries.sort_by_key(|(width, _)| std::cmp::Reverse(*width));
    queries.dedup();
    for (width, query) in queries {
        let mut rules = String::new();
        for (name, component) in &spec.components {
            let Some(props) = component.at.get(query) else {
                continue;
            };
            let decls: Vec<_> = props.iter().flat_map(|(k, v)| declarations(k, v)).collect();
            if !decls.is_empty() {
                let selector = format!("[data-rw-component={}]", css::string(name));
                writeln!(rules, "{selector}{{{}}}", block(&decls)).unwrap();
            }
        }
        if !rules.is_empty() {
            let kind = if query.starts_with("container:") {
                "container"
            } else {
                "media"
            };
            write!(out, "@{kind} (max-width:{width}px){{\n{rules}}}\n").unwrap();
        }
    }
}

pub(crate) fn node_html(out: &mut String, spec: &Spec, node: &Node) {
    node_at(out, spec, node, false);
}

fn node_at(out: &mut String, spec: &Spec, node: &Node, hidden: bool) {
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
        "badge" => "span",
        "table" => "table",
        "row" => "tr",
        "cell" if props.get("head") == Some(&Scalar::Bool(true)) => "th",
        "cell" => "td",
        "list" => "ul",
        "item" => "li",
        "figure" => "figure",
        "inline" => "span",
        "strong" => "strong",
        "sub" => "sub",
        "code" => "code",
        "pre" => "pre",
        "details" => "details",
        _ => "div",
    };
    write!(out, "<{tag}").unwrap();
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
        "details" if props.get("open") == Some(&Scalar::Bool(true)) => {
            attrs.push(("open", String::new()));
        }
        "panel" => {
            let named = attr("name");
            attrs.push((
                "role",
                if named.is_some() {
                    "region"
                } else {
                    "tabpanel"
                }
                .to_owned(),
            ));
            if hidden || named.is_some() {
                attrs.push(("hidden", String::new()));
            }
            attrs.extend(named.map(|n| ("data-rw-name", n)));
        }
        "reveal" => attrs.extend(attr("initial").map(|i| ("data-rw-initial", i))),
        "button" if tag == "button" => attrs.push(("type", "button".to_owned())),
        "button" | "link" => attrs.extend(named(&[("href", "href"), ("target", "target"), ("rel", "rel")])),
        "nav" => attrs.extend(named(&[("aria-label", "label")])),
        "input" => {
            attrs.extend(named(&[
                ("type", "type"),
                ("name", "name"),
                ("placeholder", "placeholder"),
                ("aria-label", "label"),
            ]));
            attrs.extend(node.text.clone().map(|t| ("value", t)));
        }
        _ => {}
    }
    if let Some(shows) = attr("shows") {
        attrs.push(("data-rw-shows", shows));
        if !matches!(tag, "button" | "a") {
            attrs.push(("role", "button".to_owned()));
            attrs.push(("tabindex", "0".to_owned()));
        }
    }
    if let Some(action) = &node.action {
        attrs.push((
            "data-rw-action",
            serde_json::to_string(action).unwrap_or_default(),
        ));
    }
    if matches!(tag, "button" | "input") {
        match node.state.as_deref() {
            Some("disabled") => attrs.push(("disabled", String::new())),
            Some("loading") => {
                attrs.push(("aria-busy", "true".to_owned()));
                attrs.push(("disabled", String::new()));
            }
            Some("invalid") => attrs.push(("aria-invalid", "true".to_owned())),
            _ => {}
        }
    }
    if primitive == "figure" {
        attrs.extend(named(&[("aria-label", "alt")]));
    }
    let mut image = Vec::new();
    if primitive == "media" {
        image.extend(attr("src").map(|src| ("src", asset_src(spec, &src))));
        let alt = attr("alt")
            .or_else(|| node.text.clone())
            .unwrap_or_default();
        image.push(("alt", alt));
    }
    let overlay = tag == "div" && primitive == "media";
    if !overlay {
        attrs.append(&mut image);
    }
    let style: Vec<_> = node
        .props
        .iter()
        .flat_map(|(k, v)| declarations(k, v))
        .collect();
    if !style.is_empty() {
        attrs.push(("style", block(&style)));
    }
    for (name, value) in attrs {
        write!(out, " {name}=\"{}\"", esc(&value)).unwrap();
    }
    out.push('>');
    if primitive == "figure" {
        out.push_str(&attr("src").map(|src| svg(spec, &src)).unwrap_or_default());
        out.push_str("</figure>");
        return;
    }
    if primitive == "chart" {
        out.push_str(&chart_svg(&props));
        out.push_str("</div>");
        return;
    }
    if primitive == "slot" {
        out.push_str(&esc(&props.get("name").map(scalar).unwrap_or_default()));
        out.push_str("</div>");
        return;
    }
    if VOID_PRIMITIVES.contains(&primitive) || tag == "img" {
        return;
    }
    if overlay {
        out.push_str("<img");
        for (name, value) in image {
            write!(out, " {name}=\"{}\"", esc(&value)).unwrap();
        }
        out.push_str("><div data-rw-overlay>");
    } else if let Some(text) = &node.text {
        match primitive {
            "details" => write!(out, "<summary>{}</summary>", esc(text)).unwrap(),
            "pre" => out.push_str(&esc(text)),
            _ => out.push_str(&esc(text).replace('\n', "<br>")),
        }
    }
    if primitive == "tabs" {
        let children = spec.children(node);
        let listed = children.iter().any(|c| is(spec, c, "tablist"));
        if !listed {
            let list = props.get("tablist").map(scalar).unwrap_or_default();
            tab_controls(out, spec, node, &props, &list);
        }
        let mut shown = false;
        for child in children {
            if is(spec, child, "tablist") {
                tab_controls(out, spec, node, &props, &child.component);
                continue;
            }
            let panel = is(spec, child, "panel");
            node_at(out, spec, child, panel && shown);
            shown |= panel;
        }
    } else if primitive == "shell" {
        let children = spec.children(node);
        for child in children.iter().filter(|c| is(spec, c, "nav")) {
            node_html(out, spec, child);
        }
        out.push_str("<div data-rw-main>");
        for child in children.iter().filter(|c| !is(spec, c, "nav")) {
            node_html(out, spec, child);
        }
        out.push_str("</div>");
    } else {
        for child in spec.children(node) {
            node_html(out, spec, child);
        }
    }
    if overlay {
        out.push_str("</div>");
    }
    write!(out, "</{tag}>").unwrap();
}

fn is(spec: &Spec, node: &Node, want: &str) -> bool {
    let primitive = spec
        .components
        .get(&node.component)
        .map_or(node.component.as_str(), |c| c.primitive.as_str());
    primitive == want
}

/// The tab list of a tabs node: one button per panel, the first selected.
fn tab_controls(out: &mut String, spec: &Spec, node: &Node, props: &Props, list: &str) {
    let name = |key: &str| props.get(key).map(scalar).unwrap_or_default();
    let primitive = spec
        .components
        .get(list)
        .map_or("stack", |c| c.primitive.as_str());
    write!(
        out,
        "<div role=\"tablist\" data-rw-component=\"{}\" data-rw-primitive=\"{primitive}\">",
        esc(list)
    )
    .unwrap();
    let panels = spec.children(node).iter().filter(|c| is(spec, c, "panel"));
    for (i, panel) in panels.enumerate() {
        let label = spec
            .props(panel)
            .get("label")
            .map(scalar)
            .unwrap_or_default();
        let state = if i == 0 {
            " data-rw-state=\"selected\""
        } else {
            ""
        };
        write!(
            out,
            "<button type=\"button\" role=\"tab\" data-rw-component=\"{}\" data-rw-primitive=\"button\"{state} aria-selected=\"{}\">{}</button>",
            esc(&name("tab")),
            i == 0,
            esc(&label).replace('\n', "<br>")
        )
        .unwrap();
    }
    out.push_str("</div>");
}

/// A chart as an inline svg that takes its colour from the node's `color`.
fn chart_svg(props: &Props) -> String {
    let kind = props.get("kind").map(scalar).unwrap_or_default();
    let points: Vec<f64> = props
        .get("points")
        .map(scalar)
        .and_then(|p| serde_json::from_str::<Vec<(String, f64)>>(&p).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|(_, y)| y)
        .collect();
    let (w, h, pad) = (300.0_f64, 100.0_f64, 6.0_f64);
    let mut out = format!(
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" role=\"img\" aria-label=\"{kind} chart\">"
    );
    if points.is_empty() {
        out.push_str("</svg>");
        return out;
    }
    let (lo, hi) = points
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
    let lo = if kind == "bar" { lo.min(0.0) } else { lo };
    let span = if hi > lo { hi - lo } else { 1.0 };
    let n = points.len();
    let x = |i: usize| {
        if n == 1 {
            w / 2.0
        } else {
            pad + (w - 2.0 * pad) * i as f64 / (n - 1) as f64
        }
    };
    let y = |v: f64| h - pad - (h - 2.0 * pad) * (v - lo) / span;
    if kind == "bar" {
        let slot = (w - 2.0 * pad) / n as f64;
        let base = y(0.0_f64.max(lo));
        for (i, v) in points.iter().enumerate() {
            let top = y(*v);
            write!(
                out,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"currentColor\"/>",
                pad + slot * i as f64 + slot * 0.15,
                top.min(base),
                slot * 0.7,
                (base - top).abs()
            )
            .unwrap();
        }
    } else {
        let line: Vec<String> = points
            .iter()
            .enumerate()
            .map(|(i, v)| format!("{:.2},{:.2}", x(i), y(*v)))
            .collect();
        write!(
            out,
            "<polyline points=\"{}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" vector-effect=\"non-scaling-stroke\" stroke-linejoin=\"round\"/>",
            line.join(" ")
        )
        .unwrap();
        let (ex, ey) = (x(n - 1), y(points[n - 1]));
        write!(
            out,
            "<path d=\"M{ex:.2} {ey:.2}h0\" stroke=\"currentColor\" stroke-width=\"7\" stroke-linecap=\"round\" vector-effect=\"non-scaling-stroke\"/>"
        )
        .unwrap();
    }
    out.push_str("</svg>");
    out
}

/// A file of the spec as a `data:` URI; any other `src` is returned as it is.
fn asset_src(spec: &Spec, src: &str) -> String {
    let Some(bytes) = spec.assets.get(src) else {
        return src.to_owned();
    };
    let mime = match src.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    };
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

/// The markup of an svg file of the spec without its prolog, so the page's styles and fonts apply.
fn svg(spec: &Spec, src: &str) -> String {
    let text = spec
        .assets
        .get(src)
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .unwrap_or_default();
    let at = text.find("<svg").unwrap_or(text.len());
    text[at..].trim_end().to_owned()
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

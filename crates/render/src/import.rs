use indexmap::IndexMap;
use renderwright_spec::{
    Breakpoint, CONTENT_PROPS, Component, Node, PRIMITIVES, Props, Scalar, Screen, Spec, Token,
    TokenGroup, TokenNode, TokenType,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Walks the open document, once its fonts are ready, into a [`Capture`]: every visible element
/// with the computed styles [`draft`] reads, an element holding only inline content as one text.
pub(crate) const SCRIPT: &str = r#"(async () => {
  await document.fonts.ready;
  await new Promise(r => requestAnimationFrame(() => setTimeout(r)));
  const SKIP = new Set(['script', 'style', 'noscript', 'template', 'head', 'meta', 'link', 'title', 'br']);
  const REPLACED = new Set(['img', 'svg', 'picture', 'video', 'canvas', 'iframe', 'input', 'textarea', 'select']);
  const STYLE = ['display', 'flex-direction', 'flex-wrap', 'align-items', 'justify-content',
    'row-gap', 'column-gap', 'grid-template-columns', 'padding-top', 'padding-right',
    'padding-bottom', 'padding-left', 'margin-top', 'margin-right', 'margin-bottom',
    'margin-left', 'border-top-left-radius', 'background-color', 'background-image',
    'background-size', 'background-position', 'background-repeat', 'color', 'font-family',
    'font-size', 'font-weight', 'line-height', 'text-transform'];
  const ATTRS = ['href', 'src', 'alt', 'type', 'name', 'placeholder', 'role'];
  const tag = el => el.tagName.toLowerCase();
  const squash = s => s.replace(/\s+/g, ' ').trim();
  const inline = el => !REPLACED.has(tag(el)) && getComputedStyle(el).display === 'inline'
    && [...el.children].every(inline);
  const links = el => {
    const texts = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let t; (t = texts.nextNode());) {
      const a = t.parentElement.closest('a');
      if (squash(t.textContent) && !(a && el.contains(a))) return false;
    }
    return !!el.querySelector('a');
  };
  const svg = (el, cs) => {
    const copy = el.cloneNode(true);
    const r = el.getBoundingClientRect();
    copy.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
    copy.setAttribute('width', r.width);
    copy.setAttribute('height', r.height);
    copy.style.color = cs.color;
    const xml = new XMLSerializer().serializeToString(copy);
    return 'data:image/svg+xml;base64,' + btoa(unescape(encodeURIComponent(xml)));
  };
  const source = (el, cs) => {
    const img = { img: el, picture: el.querySelector('img') }[tag(el)];
    if (img) return img.currentSrc || img.src;
    if (tag(el) === 'svg') return svg(el, cs);
    if (tag(el) === 'video') return el.poster;
  };
  const style = cs => Object.fromEntries(STYLE.map(k => [k, cs.getPropertyValue(k)]));
  const kids = el => [...el.childNodes].flatMap(k => {
    if (k.nodeType === Node.TEXT_NODE) {
      const text = squash(k.textContent);
      return text ? [{ tag: '#text', text, style: style(getComputedStyle(el)) }] : [];
    }
    if (k.nodeType !== Node.ELEMENT_NODE || SKIP.has(tag(k))) return [];
    const cs = getComputedStyle(k);
    if (cs.display === 'contents') return kids(k);
    const r = k.getBoundingClientRect();
    if (cs.display === 'none' || cs.visibility === 'hidden' || !r.width || !r.height) return [];
    return [node(k, cs)];
  });
  const node = (el, cs) => {
    const out = { tag: tag(el), attrs: {}, style: style(cs), children: [] };
    for (const a of ATTRS) if (el.hasAttribute(a)) out.attrs[a] = el.getAttribute(a);
    if (REPLACED.has(out.tag)) {
      const src = source(el, cs);
      if (src) out.attrs.src = src;
      const img = out.tag === 'picture' && el.querySelector('img');
      if (img && img.hasAttribute('alt')) out.attrs.alt = img.alt;
      return out;
    }
    const text = squash(el.textContent);
    if (text && [...el.children].every(inline) && !links(el)) out.text = text;
    else out.children = kids(el);
    return out;
  };
  const body = node(document.body, getComputedStyle(document.body));
  if (/^(transparent|rgba\(.*, 0\))$/.test(body.style['background-color'])) {
    body.style['background-color'] = getComputedStyle(document.documentElement).backgroundColor;
  }
  return { title: document.title, body };
})()"#;

const PADDING: [&str; 4] = [
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
];
const MARGIN: [&str; 4] = ["margin-top", "margin-right", "margin-bottom", "margin-left"];

/// A page as [`capture`](crate::capture) walked it: what [`draft`] turns into a spec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Capture {
    pub title: String,
    pub body: CapturedNode,
}

/// One visible element of a captured page, or `#text` for text beside elements.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CapturedNode {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub attrs: IndexMap<String, String>,
    /// Computed CSS values by property name.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub style: IndexMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<CapturedNode>,
}

impl CapturedNode {
    fn style(&self, key: &str) -> Option<&str> {
        self.style.get(key).map(String::as_str)
    }

    fn px(&self, key: &str) -> Option<f64> {
        px(self.style(key)?)
    }

    fn max_px(&self, keys: &[&str]) -> Option<f64> {
        keys.iter()
            .filter_map(|k| self.px(k))
            .reduce(f64::max)
            .filter(|v| *v > 0.0)
    }

    /// How many descendants match `f`.
    fn count(&self, f: &impl Fn(&CapturedNode) -> bool) -> usize {
        self.children
            .iter()
            .map(|c| usize::from(f(c)) + c.count(f))
            .sum()
    }

    fn navigates(&self) -> bool {
        self.tag == "nav" || self.attrs.get("role").is_some_and(|r| r == "navigation")
    }

    /// Whether its elements flow inline, side by side, when it is neither flex nor grid; none
    /// when it holds fewer than two.
    fn flows_inline(&self) -> Option<bool> {
        let elements: Vec<_> = self.children.iter().filter(|c| c.tag != "#text").collect();
        (elements.len() >= 2).then(|| {
            elements
                .iter()
                .all(|c| c.style("display").is_some_and(|d| d.starts_with("inline")))
        })
    }

    /// Its background image as declarations for a node's `css`, defaults left out.
    fn background(&self) -> Option<String> {
        if self.tag == "#text" {
            return None;
        }
        let image = self.style("background-image").filter(|i| *i != "none")?;
        let mut css = format!("background-image:{image}");
        for (key, default) in [
            ("background-size", "auto"),
            ("background-position", "0% 0%"),
            ("background-repeat", "repeat"),
        ] {
            if let Some(value) = self.style(key).filter(|v| *v != default) {
                css.push_str(&format!(";{key}:{value}"));
            }
        }
        Some(css)
    }

    /// Every value naming images: a `src` URL, or (marked `true`) a computed CSS image list.
    fn sources(&mut self) -> Vec<(bool, &mut String)> {
        let mut out = Vec::new();
        out.extend(self.attrs.get_mut("src").map(|s| (false, s)));
        if self.tag != "#text" {
            out.extend(self.style.get_mut("background-image").map(|s| (true, s)));
        }
        for child in &mut self.children {
            out.extend(child.sources());
        }
        out
    }
}

impl Capture {
    /// Every image URL the capture references, other than data URIs.
    pub(crate) fn assets(&mut self) -> Vec<String> {
        let mut urls: Vec<String> = Vec::new();
        for (css, source) in self.body.sources() {
            for url in urls_in(source, css) {
                if !url.is_empty() && !url.starts_with("data:") && !urls.contains(&url) {
                    urls.push(url);
                }
            }
        }
        urls
    }

    /// Replaces each asset URL with its inlined form, such as a data URI.
    pub(crate) fn inline(&mut self, inlined: &IndexMap<String, String>) {
        for (css, source) in self.body.sources() {
            for url in urls_in(source, css) {
                if let Some(data) = inlined.get(&url) {
                    *source = source.replace(&url, data);
                }
            }
        }
    }
}

/// The URLs a `src` value, or the `url("…")`s of a computed CSS value, name.
fn urls_in(value: &str, css: bool) -> Vec<String> {
    if !css {
        return vec![value.to_owned()];
    }
    value
        .split("url(\"")
        .skip(1)
        .filter_map(|rest| rest.split_once("\")").map(|(url, _)| url.to_owned()))
        .collect()
}

/// A draft spec of one screen at one breakpoint, every node naming its primitive and every
/// design prop a reference to a `light` theme token named by its value.
pub fn draft(
    capture: &Capture,
    name: &str,
    screen: &str,
    breakpoint: &str,
    size: Breakpoint,
) -> Spec {
    let mut tokens = Tokens::default();
    let mut page = Props::new();
    if let Some(background) = capture
        .body
        .style("background-color")
        .and_then(|c| tokens.color(c))
    {
        page.insert("background".into(), background);
    }
    let body = capture
        .body
        .children
        .iter()
        .filter_map(|c| tokens.node(c))
        .collect();
    let title = match capture.title.trim() {
        "" => screen,
        title => title,
    };
    Spec {
        name: name.to_owned(),
        breakpoints: IndexMap::from([(breakpoint.to_owned(), size)]),
        themes: IndexMap::from([("light".to_owned(), tokens.theme())]),
        page: Some("page".to_owned()),
        components: IndexMap::from([("page".to_owned(), component("stack", page))]),
        screens: IndexMap::from([(
            screen.to_owned(),
            Screen {
                title: title.to_owned(),
                body,
            },
        )]),
    }
}

/// Moves the props of nodes sharing a primitive and the exact same design and layout props,
/// seen at least twice, into one component `<primitive>-<n>` numbered in document order; those
/// nodes keep only their text, content props and children.
pub fn cluster(mut spec: Spec) -> Spec {
    let mut seen = IndexMap::<String, (String, Props, usize)>::new();
    walk(&mut spec, &mut |node| {
        if let Some((key, props)) = signature(node) {
            let entry = seen
                .entry(key)
                .or_insert_with(|| (node.component.clone(), props, 0));
            entry.2 += 1;
        }
    });
    let mut numbers = IndexMap::<String, usize>::new();
    let mut names = IndexMap::new();
    for (key, (primitive, props, count)) in seen {
        if count < 2 {
            continue;
        }
        let n = numbers.entry(primitive.clone()).or_default();
        *n += 1;
        let name = format!("{primitive}-{n}");
        spec.components
            .insert(name.clone(), component(&primitive, props));
        names.insert(key, name);
    }
    walk(&mut spec, &mut |node| {
        if let Some(name) = signature(node).and_then(|(key, _)| names.get(&key)) {
            node.component = name.clone();
            node.props
                .retain(|k, _| CONTENT_PROPS.contains(&k.as_str()));
        }
    });
    spec
}

fn walk(spec: &mut Spec, f: &mut impl FnMut(&mut Node)) {
    fn each(nodes: &mut [Node], f: &mut impl FnMut(&mut Node)) {
        for node in nodes {
            f(node);
            each(&mut node.children, f);
        }
    }
    for screen in spec.screens.values_mut() {
        each(&mut screen.body, f);
    }
}

/// The key a node clusters on, with its design and layout props, when it names a primitive
/// and has any.
fn signature(node: &Node) -> Option<(String, Props)> {
    if !PRIMITIVES.contains(&node.component.as_str()) {
        return None;
    }
    let mut props: Props = node
        .props
        .iter()
        .filter(|(k, _)| !CONTENT_PROPS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if props.is_empty() {
        return None;
    }
    props.sort_keys();
    Some((format!("{}{props:?}", node.component), props))
}

fn component(primitive: &str, props: Props) -> Component {
    Component {
        primitive: primitive.to_owned(),
        props,
        variants: IndexMap::new(),
        states: IndexMap::new(),
        variant_states: IndexMap::new(),
        children: Vec::new(),
    }
}

/// The tokens a draft references, collected in document order.
#[derive(Default)]
struct Tokens {
    colors: Vec<String>,
    space: Vec<f64>,
    radius: Vec<f64>,
    types: Named,
}

/// Token values by name.
type Named = Vec<(String, Value)>;

impl Tokens {
    fn node(&mut self, captured: &CapturedNode) -> Option<Node> {
        let primitive = primitive(captured);
        let props = self.props(captured, primitive);
        let mut children: Vec<Node> = captured
            .children
            .iter()
            .filter_map(|c| self.node(c))
            .collect();
        let css = captured.background();
        if primitive == "stack" && props.is_empty() && css.is_none() && captured.text.is_none() {
            match children.len() {
                0 => return None,
                1 => return children.pop(),
                _ => {}
            }
        }
        Some(Node {
            id: None,
            component: primitive.to_owned(),
            variant: None,
            state: None,
            text: captured.text.clone(),
            props,
            css,
            children,
        })
    }

    fn props(&mut self, node: &CapturedNode, primitive: &str) -> Props {
        let mut props = Props::new();
        let mut put = |key: &str, value: Option<Scalar>| {
            if let Some(value) = value {
                props.insert(key.to_owned(), value);
            }
        };
        if let Some(level) = node
            .tag
            .strip_prefix('h')
            .and_then(|l| l.parse::<i64>().ok())
        {
            put("level", Some(Scalar::Int(level)));
        }
        if node.tag != "#text" {
            put(
                "background",
                node.style("background-color").and_then(|c| self.color(c)),
            );
            for (prop, sides) in [("padding", PADDING), ("margin", MARGIN)] {
                put(prop, node.max_px(&sides).map(|v| self.space(v)));
            }
            let radius = node.max_px(&["border-top-left-radius"]);
            put(
                "radius",
                radius.map(|v| dimension("radius", &mut self.radius, v)),
            );
        }
        if matches!(primitive, "stack" | "nav" | "grid") {
            let display = node.style("display").unwrap_or_default();
            let flex = display.ends_with("flex");
            if flex {
                let default = if primitive == "nav" { "row" } else { "column" };
                let direction = node
                    .style("flex-direction")
                    .and_then(|d| d.split('-').next());
                put("direction", direction.filter(|d| *d != default).map(word));
                let wrap = node.style("flex-wrap").filter(|w| w.starts_with("wrap"));
                put("wrap", wrap.map(|_| word("wrap")));
                put(
                    "justify",
                    node.style("justify-content").and_then(justify).map(word),
                );
            }
            let grid = display.ends_with("grid");
            match (flex || grid, primitive, node.flows_inline()) {
                (false, "nav", Some(false)) => {
                    put("direction", Some(word("column")));
                    put("align", Some(word("stretch")));
                }
                (false, "stack", Some(true)) => {
                    put("direction", Some(word("row")));
                    put("wrap", Some(word("wrap")));
                }
                _ => {}
            }
            if flex || grid {
                put("align", node.style("align-items").and_then(align).map(word));
                let gap = node.max_px(&["row-gap", "column-gap"]);
                put("gap", gap.map(|v| self.space(v)));
            }
            if primitive == "grid" {
                let tracks = node
                    .style("grid-template-columns")
                    .map_or(0, |t| t.split_whitespace().filter_map(px).count());
                put(
                    "columns",
                    (tracks > 0).then(|| Scalar::Int(tracks.min(12) as i64)),
                );
            }
        }
        if node.text.is_some() || primitive == "input" {
            put("color", node.style("color").and_then(|c| self.color(c)));
            put("typography", self.typography(node));
            let case = node
                .style("text-transform")
                .filter(|t| matches!(*t, "uppercase" | "lowercase"));
            put("case", case.map(word));
        }
        let content: &[&str] = match primitive {
            "link" | "button" => &["href"],
            "media" => &["src", "alt"],
            "input" => &["type", "name", "placeholder"],
            _ => &[],
        };
        for key in content {
            put(key, node.attrs.get(*key).map(|v| Scalar::Str(v.clone())));
        }
        props
    }

    fn color(&mut self, css: &str) -> Option<Scalar> {
        let hex = hex(css)?;
        if !self.colors.contains(&hex) {
            self.colors.push(hex.clone());
        }
        Some(reference("color", &hex))
    }

    fn space(&mut self, px: f64) -> Scalar {
        dimension("space", &mut self.space, px)
    }

    fn typography(&mut self, node: &CapturedNode) -> Option<Scalar> {
        let size = node.px("font-size").filter(|s| *s > 0.0)?;
        let weight = node.style("font-weight")?.parse::<f64>().ok()?;
        let family: Vec<_> = node
            .style("font-family")?
            .split(',')
            .map(|f| f.trim().trim_matches(['"', '\'']).to_owned())
            .filter(|f| !f.is_empty())
            .collect();
        let family = match family.as_slice() {
            [] => return None,
            [one] => json!(one),
            _ => json!(family),
        };
        let line = node
            .style("line-height")
            .and_then(px)
            .map_or(1.2, |l| l / size);
        let value = json!({
            "fontFamily": family,
            "fontSize": measure(size),
            "fontWeight": number(weight),
            "lineHeight": (line * 1000.0).round() / 1000.0,
        });
        let base = format!("{}-{}", key(size), key(weight));
        let name = match self.types.iter().find(|(_, v)| *v == value) {
            Some((name, _)) => name.clone(),
            None => {
                let same = self
                    .types
                    .iter()
                    .filter(|(n, _)| n.split('-').take(2).eq(base.split('-')))
                    .count();
                let name = match same {
                    0 => base,
                    n => format!("{base}-{}", n + 1),
                };
                self.types.push((name.clone(), value));
                name
            }
        };
        Some(reference("type", &name))
    }

    fn theme(mut self) -> TokenGroup {
        self.colors.sort();
        let order = |a: &f64, b: &f64| a.total_cmp(b);
        self.space.sort_by(order);
        self.radius.sort_by(order);
        let rank = |name: &str| -> Vec<f64> {
            name.split('-')
                .map(|p| p.replace('_', ".").parse().unwrap_or(0.0))
                .collect()
        };
        self.types.sort_by(|(a, _), (b, _)| {
            let (a, b) = (rank(a), rank(b));
            a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
        });
        let dimensions =
            |values: Vec<f64>| values.into_iter().map(|v| (key(v), measure(v))).collect();
        let colors = self.colors.into_iter().map(|h| (format!("#{h}"), h));
        let groups: [(&str, TokenType, Named); 4] = [
            (
                "color",
                TokenType::Color,
                colors.map(|(v, h)| (h, json!(v))).collect(),
            ),
            ("space", TokenType::Dimension, dimensions(self.space)),
            ("radius", TokenType::Dimension, dimensions(self.radius)),
            ("type", TokenType::Typography, self.types),
        ];
        TokenGroup {
            children: groups
                .into_iter()
                .filter(|(.., tokens)| !tokens.is_empty())
                .map(|(name, kind, tokens)| (name.to_owned(), group(kind, tokens)))
                .collect(),
            ..TokenGroup::default()
        }
    }
}

fn group(kind: TokenType, tokens: Named) -> TokenNode {
    TokenNode::Group(TokenGroup {
        kind: Some(kind),
        children: tokens
            .into_iter()
            .map(|(name, value)| {
                let token = Token {
                    kind: None,
                    value,
                    description: None,
                    deprecated: None,
                    extensions: None,
                };
                (name, TokenNode::Token(token))
            })
            .collect(),
        ..TokenGroup::default()
    })
}

fn primitive(node: &CapturedNode) -> &'static str {
    let display = node.style("display").unwrap_or_default();
    let painted = node.style("background-color").and_then(hex).is_some();
    let padded = node.max_px(&PADDING).is_some();
    match node.tag.as_str() {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "a" if painted && padded => "button",
        "a" => "link",
        "button" => "button",
        "input" | "textarea" | "select" => "input",
        "img" | "svg" | "picture" | "video" | "canvas" | "iframe" => "media",
        _ if node.navigates() => "nav",
        "header"
            if node.count(&|c| c.tag == "a") >= 2 && node.count(&CapturedNode::navigates) == 0 =>
        {
            "nav"
        }
        _ if display.ends_with("grid") => "grid",
        _ if node.text.is_some() => "text",
        _ => "stack",
    }
}

fn dimension(group: &str, values: &mut Vec<f64>, px: f64) -> Scalar {
    let px = (px * 100.0).round() / 100.0;
    if !values.contains(&px) {
        values.push(px);
    }
    reference(group, &key(px))
}

fn reference(group: &str, name: &str) -> Scalar {
    Scalar::Str(format!("{{{group}.{name}}}"))
}

fn word(w: &str) -> Scalar {
    Scalar::Str(w.to_owned())
}

/// A token name for a number: whole numbers as is, any fraction after `_`.
fn key(n: f64) -> String {
    number(n).to_string().replace('.', "_")
}

fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

fn measure(px: f64) -> Value {
    json!({"value": number(px), "unit": "px"})
}

fn px(css: &str) -> Option<f64> {
    css.strip_suffix("px")?.parse().ok()
}

fn justify(css: &str) -> Option<&'static str> {
    Some(match css {
        "start" | "flex-start" | "left" => "start",
        "center" => "center",
        "end" | "flex-end" | "right" => "end",
        "space-between" => "between",
        "space-around" => "around",
        "space-evenly" => "evenly",
        _ => return None,
    })
}

fn align(css: &str) -> Option<&'static str> {
    Some(match css {
        "start" | "flex-start" | "self-start" => "start",
        "center" => "center",
        "end" | "flex-end" | "self-end" => "end",
        "stretch" => "stretch",
        "baseline" => "baseline",
        _ => return None,
    })
}

/// A computed colour as lowercase hex without `#`, `rrggbb` or `rrggbbaa` when not opaque;
/// none when fully transparent or not an sRGB colour.
fn hex(css: &str) -> Option<String> {
    if let Some(hex) = css.strip_prefix('#') {
        return (matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hex.to_ascii_lowercase());
    }
    let args = css
        .strip_prefix("rgba(")
        .or_else(|| css.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<f64> = args
        .split([',', ' ', '/'])
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (rgb, alpha) = match parts.as_slice() {
        [r, g, b] => ([*r, *g, *b], 1.0),
        [r, g, b, a] => ([*r, *g, *b], *a),
        _ => return None,
    };
    if alpha <= 0.0 {
        return None;
    }
    let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    let mut out: String = rgb.iter().map(|v| format!("{:02x}", byte(*v))).collect();
    if alpha < 1.0 {
        out.push_str(&format!("{:02x}", byte(alpha * 255.0)));
    }
    Some(out)
}

use std::fmt::{self, Write};

use indexmap::IndexMap;
use serde::Deserialize;

use crate::matrix::Cell;

/// Walks the `data-rw` elements under `<body>` and returns them as `TreeNode`s.
pub(crate) const SCRIPT: &str = r#"(() => {
  const words = s => {
    if (s.display === "grid" || s.display === "inline-grid")
      return ["grid=" + s.gridTemplateColumns.split(" ").filter(t => t && t !== "0px").length];
    if (s.display !== "flex" && s.display !== "inline-flex") return [];
    const out = ["flex=" + s.flexDirection];
    if (s.flexWrap !== "nowrap") out.push(s.flexWrap);
    if (!["normal", "stretch"].includes(s.alignItems)) out.push("align=" + s.alignItems);
    if (!["normal", "flex-start"].includes(s.justifyContent)) out.push("justify=" + s.justifyContent);
    return out;
  };
  const text = el => {
    if (["INPUT", "TEXTAREA"].includes(el.tagName)) return el.value;
    if (el.tagName === "SELECT") return el.selectedOptions[0]?.text ?? "";
    if (el.tagName === "IMG") return el.alt;
    if (el.dataset.rwPrimitive === "media") return el.querySelector(":scope > img").alt;
    if (el.dataset.rwPrimitive === "icon") return el.getAttribute("aria-label") ?? "";
    if (el.dataset.rwPrimitive === "code") return el.textContent;
    return [...el.childNodes].filter(n => n.nodeType === Node.TEXT_NODE).map(n => n.data).join(" ");
  };
  const rgba = c => {
    const [r, g, b, a = 1] = c.match(/[\d.]+/g).map(Number);
    return [r, g, b, a];
  };
  const over = ([r, g, b, a], under) => [r, g, b].map((c, i) => c * a + under[i] * (1 - a));
  const mix = (top, under, o) => top.map((c, i) => c * o + under[i] * (1 - o));
  const lum = c => c.map(v => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const ratio = (a, b) => {
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  const contrast = (el, s) => {
    const placeholder = ["INPUT", "TEXTAREA"].includes(el.tagName) && !el.value;
    const shown = placeholder ? el.placeholder : ["media", "icon"].includes(el.dataset.rwPrimitive) ? "" : text(el);
    if (!shown.trim() || el.closest('[data-rw-state="disabled"]') || el.matches("[disabled], [aria-disabled=true], :has(> [disabled])")) return [];
    const chain = [];
    for (let e = el; e; e = e.parentElement) {
      const es = getComputedStyle(e);
      chain.unshift([+es.opacity, rgba(es.backgroundColor), e !== el && e.dataset.rwPrimitive === "media"]);
    }
    const fg = rgba(placeholder ? getComputedStyle(el, "::placeholder").color : s.color);
    const score = image => {
      let back = [255, 255, 255];
      const groups = [];
      for (const [opacity, background, media] of chain) {
        if (opacity < 1) groups.push([back, opacity]);
        back = over(background, back);
        if (media) back = image;
      }
      const [f, b] = groups.reduceRight(([f, b], [d, o]) => [mix(f, d, o), mix(b, d, o)], [over(fg, back), back]);
      return ratio(f, b);
    };
    const images = chain.some(([, , media]) => media)
      ? Array.from({length: 256}, (_, g) => [g, g, g]) : [null];
    const worst = Math.min(...images.map(score));
    const size = parseFloat(s.fontSize);
    const min = size >= 24 || (size >= 14 * 4 / 3 && +s.fontWeight >= 700) ? 3 : 4.5;
    return worst < min ? [{kind: "contrast", ratio: worst, min}] : [];
  };
  const overflow = (el, s) => [["x", el.scrollWidth, el.clientWidth, s.overflowX], ["y", el.scrollHeight, el.clientHeight, s.overflowY]]
    .filter(([, content, room, mode]) => content > room && !["auto", "scroll"].includes(mode))
    .map(([axis, content, room, mode]) =>
      ({kind: el.tagName === "INPUT" || mode !== "visible" ? "clipped" : "overflow", axis, content, room}));
  const marks = el => [
    ...(el.dataset.rwIcon ? ["icon=" + el.dataset.rwIcon] : []),
    ...(el.tagName === "TH" ? ["header"] : []),
    ...(el.ariaSelected === "true" ? ["active"] : []),
    ...(el.querySelector(":scope > input")?.checked ? ["checked"] : []),
    ...(el.matches("[disabled], [aria-disabled=true], :has(> [disabled])") ? ["disabled"] : []),
    ...(el.ariaInvalid === "true" ? ["error"] : []),
  ];
  const walk = parent => [...parent.children].flatMap(el => {
    const d = el.dataset;
    if (!d.rwComponent) return walk(el);
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    const [x, y] = [Math.round(r.left + scrollX), Math.round(r.top + scrollY)];
    return [{
      component: d.rwComponent,
      primitive: d.rwPrimitive,
      id: d.rwId ?? null,
      variant: d.rwVariant ?? null,
      state: d.rwState ?? null,
      text: text(el).replace(/\s+/g, " ").trim() || null,
      tokens: d.rwTokens ? JSON.parse(d.rwTokens) : {},
      layout: [...words(s), ...marks(el)],
      bounds: {x, y, width: Math.round(r.right + scrollX) - x, height: Math.round(r.bottom + scrollY) - y},
      issues: [...contrast(el, s), ...overflow(el, s)],
      children: walk(el),
    }];
  });
  return walk(document.body);
})()"#;

/// How much of the tree an export shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Level {
    /// Components and text.
    L0,
    /// Adds primitive, variant, state, layout and token refs.
    L1,
    /// Adds bounding boxes.
    L2,
}

/// Which part of a tree an outline shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    /// Only the subtree of the node with this id.
    pub node: Option<String>,
    /// Only the nodes whose component or primitive this is, each with its subtree.
    pub component: Option<String>,
    /// With `component`, only the matches in this variant.
    pub variant: Option<String>,
    /// With `component`, only the matches in this state.
    pub state: Option<String>,
    /// Only this many levels of nodes; a node with hidden children ends in `+N`.
    pub depth: Option<usize>,
    /// Only the measured issues.
    pub issues_only: bool,
}

/// A tree and, on request, a PNG of one of its nodes.
#[derive(Debug, Clone)]
pub struct Export {
    pub tree: Tree,
    pub crop: Option<Vec<u8>>,
}

/// A node's box in CSS pixels, relative to the top left of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Bounds {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
}

/// A problem measured in the render.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Issue {
    /// WCAG contrast of the text against its composited background, under `min`.
    Contrast { ratio: f64, min: f64 },
    /// Content spills out of the node's box.
    Overflow { axis: Axis, content: i64, room: i64 },
    /// Content is cut off by the node's box.
    Clipped { axis: Axis, content: i64, room: i64 },
    /// The node's box intersects that of an earlier sibling.
    Overlap {
        with: String,
        width: i64,
        height: i64,
    },
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Issue::Contrast { ratio, min } => {
                write!(f, "contrast {:.1}:1 < {min}", (ratio * 10.0).floor() / 10.0)
            }
            Issue::Overflow {
                axis,
                content,
                room,
            } => write!(f, "overflow {axis} {content} > {room}"),
            Issue::Clipped {
                axis,
                content,
                room,
            } => write!(f, "clipped {axis} {content} > {room}"),
            Issue::Overlap {
                with,
                width,
                height,
            } => write!(f, "overlaps {with} {width}x{height}"),
        }
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Axis::X => "x",
            Axis::Y => "y",
        })
    }
}

/// One rendered `data-rw` element.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TreeNode {
    pub component: String,
    pub primitive: String,
    pub id: Option<String>,
    pub variant: Option<String>,
    pub state: Option<String>,
    pub text: Option<String>,
    /// Prop to token path.
    pub tokens: IndexMap<String, String>,
    /// Computed layout as words: `flex=row`, `wrap`, `align=center`, `grid=3`…, then an icon's
    /// `icon=<name>`, `header` on a header cell, `active` on the active tab, and `checked`,
    /// `disabled` and `error` on a form control.
    pub layout: Vec<String>,
    pub bounds: Bounds,
    pub issues: Vec<Issue>,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// `component#id`, or the component alone.
    pub fn label(&self) -> String {
        match &self.id {
            Some(id) => format!("{}#{id}", self.component),
            None => self.component.clone(),
        }
    }
}

/// The semantic tree of one rendered cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub cell: Cell,
    pub nodes: Vec<TreeNode>,
}

impl Tree {
    /// A tree of measured nodes, with sibling overlaps added and each overflow reported only
    /// on the innermost node it spills from.
    pub(crate) fn new(cell: Cell, mut nodes: Vec<TreeNode>) -> Self {
        settle(&mut nodes);
        Self { cell, nodes }
    }

    /// Every node's issues, depth first.
    pub fn issues(&self) -> Vec<(&TreeNode, &Issue)> {
        issues(&self.nodes)
    }

    /// The nodes a scope starts from, or None when it names no node in the tree.
    pub fn roots(&self, scope: &Scope) -> Option<Vec<&TreeNode>> {
        let within = match &scope.node {
            Some(id) => vec![self.find(id)?],
            None => self.nodes.iter().collect(),
        };
        let Some(component) = &scope.component else {
            return Some(within);
        };
        let wanted = |n: &TreeNode| {
            (n.component == *component || n.primitive == *component)
                && [(&scope.variant, &n.variant), (&scope.state, &n.state)]
                    .iter()
                    .all(|(want, has)| want.is_none() || want == has)
        };
        let mut out = Vec::new();
        let mut stack: Vec<&TreeNode> = within.into_iter().rev().collect();
        while let Some(node) = stack.pop() {
            if wanted(node) {
                out.push(node);
            } else {
                stack.extend(node.children.iter().rev());
            }
        }
        Some(out)
    }

    /// The first node, depth first, whose id is `id`.
    pub fn find(&self, id: &str) -> Option<&TreeNode> {
        fn find<'a>(nodes: &'a [TreeNode], id: &str) -> Option<&'a TreeNode> {
            nodes.iter().find_map(|n| {
                (n.id.as_deref() == Some(id))
                    .then_some(n)
                    .or_else(|| find(&n.children, id))
            })
        }
        find(&self.nodes, id)
    }

    /// The compact outline of the whole tree.
    pub fn text(&self, level: Level) -> String {
        self.outline(level, &Scope::default())
            .expect("the whole tree is in scope")
    }

    /// The compact outline of a scope: a header naming the cell and the scope, one line per node
    /// indented by depth, then at L1 and above the `styles:` every instance of a component,
    /// variant and state shares, then the `issues:` measured in the scope.
    pub fn outline(&self, level: Level, scope: &Scope) -> Option<String> {
        let roots = self.roots(scope)?;
        let mut out = self.cell.to_string();
        let named = [
            ("node", &scope.node),
            ("match", &scope.component),
            ("match_variant", &scope.variant),
            ("match_state", &scope.state),
        ];
        for (key, value) in named {
            if let Some(value) = value {
                write!(out, " {key}={value}").unwrap();
            }
        }
        if let Some(depth) = scope.depth {
            write!(out, " depth={depth}").unwrap();
        }
        if scope.issues_only {
            out.push_str(" issues");
        }
        out.push('\n');
        if !scope.issues_only && scope.depth != Some(0) {
            let mut shown = Vec::new();
            visible(
                roots.iter().copied(),
                scope.depth.unwrap_or(usize::MAX),
                &mut shown,
            );
            let shared = if level >= Level::L1 {
                shared_styles(&shown)
            } else {
                Vec::new()
            };
            for node in &roots {
                line(&mut out, node, level, 0, scope.depth, &shared);
            }
            if !shared.is_empty() {
                out.push_str("styles:\n");
            }
            for (kind, words) in &shared {
                writeln!(out, "{kind}: {}", words.join(" ")).unwrap();
            }
        }
        let issues = issues(roots);
        if !issues.is_empty() {
            out.push_str("issues:\n");
        }
        for (node, issue) in issues {
            writeln!(out, "{}: {issue}", node.label()).unwrap();
        }
        Some(out)
    }
}

/// Every issue of `nodes` and their descendants, depth first.
pub fn issues<'a>(nodes: impl IntoIterator<Item = &'a TreeNode>) -> Vec<(&'a TreeNode, &'a Issue)> {
    let mut out = Vec::new();
    for node in nodes {
        out.extend(node.issues.iter().map(|issue| (node, issue)));
        out.extend(issues(&node.children));
    }
    out
}

fn visible<'a>(
    nodes: impl IntoIterator<Item = &'a TreeNode>,
    depth: usize,
    out: &mut Vec<&'a TreeNode>,
) {
    if depth == 0 {
        return;
    }
    for node in nodes {
        out.push(node);
        visible(&node.children, depth - 1, out);
    }
}

/// `component variant=… state=…`: what a node's shared style is keyed by.
fn kind(node: &TreeNode) -> String {
    let mut out = node.component.clone();
    for (key, value) in [("variant", &node.variant), ("state", &node.state)] {
        if let Some(value) = value {
            write!(out, " {key}={value}").unwrap();
        }
    }
    out
}

/// A node's L1 words after its variant and state: primitive, layout and token refs.
fn style(node: &TreeNode) -> Vec<String> {
    let primitive =
        (node.primitive != node.component).then(|| format!("primitive={}", node.primitive));
    primitive
        .into_iter()
        .chain(node.layout.iter().cloned())
        .chain(
            node.tokens
                .iter()
                .map(|(prop, path)| format!("{prop}={{{path}}}")),
        )
        .collect()
}

/// For each kind shown more than once, the style words all its shown nodes have, in order.
fn shared_styles(shown: &[&TreeNode]) -> Vec<(String, Vec<String>)> {
    let mut kinds: IndexMap<String, (usize, Vec<String>)> = IndexMap::new();
    for node in shown {
        let words = style(node);
        kinds
            .entry(kind(node))
            .and_modify(|(count, common)| {
                *count += 1;
                common.retain(|w| words.contains(w));
            })
            .or_insert((1, words));
    }
    kinds
        .into_iter()
        .filter(|(_, (count, common))| *count > 1 && !common.is_empty())
        .map(|(kind, (_, common))| (kind, common))
        .collect()
}

const MAX_OVERLAP_ISSUES: usize = 1000;

/// Adds overlaps between siblings, drops an overflow that comes from deeper down and is reported
/// there, and returns the axes on which `nodes` or their descendants overflow.
fn settle(nodes: &mut [TreeNode]) -> Vec<Axis> {
    let mut spilled = Vec::new();
    for node in nodes.iter_mut() {
        let inner = settle(&mut node.children);
        let b = node.bounds;
        let (x, y) = node.children.iter().fold((false, false), |(x, y), c| {
            let c = c.bounds;
            (
                x || c.x < b.x || c.x.saturating_add(c.width) > b.x.saturating_add(b.width),
                y || c.y < b.y || c.y.saturating_add(c.height) > b.y.saturating_add(b.height),
            )
        });
        let own = |axis: &Axis| !inner.contains(axis) || if *axis == Axis::X { x } else { y };
        node.issues
            .retain(|i| !matches!(i, Issue::Overflow { axis, .. } if !own(axis)));
        spilled.extend(inner);
        spilled.extend(node.issues.iter().filter_map(|i| match i {
            Issue::Overflow { axis, .. } => Some(*axis),
            _ => None,
        }));
    }
    let mut overlaps = 0usize;
    'outer: for later in 1..nodes.len() {
        for earlier in 0..later {
            let (a, b) = (nodes[earlier].bounds, nodes[later].bounds);
            let width =
                a.x.saturating_add(a.width)
                    .min(b.x.saturating_add(b.width))
                    .saturating_sub(a.x.max(b.x));
            let height =
                a.y.saturating_add(a.height)
                    .min(b.y.saturating_add(b.height))
                    .saturating_sub(a.y.max(b.y));
            if width > 0 && height > 0 {
                let with = nodes[earlier].label();
                nodes[later].issues.push(Issue::Overlap {
                    with,
                    width,
                    height,
                });
                overlaps += 1;
                if overlaps >= MAX_OVERLAP_ISSUES {
                    break 'outer;
                }
            }
        }
    }
    spilled
}

fn line(
    out: &mut String,
    node: &TreeNode,
    level: Level,
    depth: usize,
    limit: Option<usize>,
    shared: &[(String, Vec<String>)],
) {
    write!(out, "{:width$}{}", "", node.label(), width = depth * 2).unwrap();
    if level >= Level::L1 {
        for (key, value) in [("variant", &node.variant), ("state", &node.state)] {
            if let Some(value) = value {
                write!(out, " {key}={value}").unwrap();
            }
        }
        let kind = kind(node);
        let common = shared
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(&[][..], |(_, words)| words.as_slice());
        for word in style(node).iter().filter(|w| !common.contains(w)) {
            write!(out, " {word}").unwrap();
        }
    }
    let hidden = limit.is_some_and(|l| depth + 1 >= l) && !node.children.is_empty();
    if hidden {
        write!(out, " +{}", node.children.len()).unwrap();
    }
    if level >= Level::L2 {
        let b = node.bounds;
        write!(out, " box={},{},{},{}", b.x, b.y, b.width, b.height).unwrap();
    }
    if let Some(text) = &node.text {
        write!(out, " {}", serde_json::Value::from(text.as_str())).unwrap();
    }
    out.push('\n');
    if !hidden {
        for child in &node.children {
            line(out, child, level, depth + 1, limit, shared);
        }
    }
}

/// The part of a PNG under `bounds`, clipped to the image.
pub(crate) fn crop(png: &[u8], bounds: Bounds) -> Result<Vec<u8>, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
    let info = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    let channels = info.color_type.samples();
    let clamp = |v: i64, max: u32| v.clamp(0, i64::from(max)) as usize;
    let (x0, x1) = (
        clamp(bounds.x, info.width),
        clamp(bounds.x.saturating_add(bounds.width), info.width),
    );
    let (y0, y1) = (
        clamp(bounds.y, info.height),
        clamp(bounds.y.saturating_add(bounds.height), info.height),
    );
    if x0 >= x1 || y0 >= y1 {
        return Err(format!("{bounds:?} lies outside the render"));
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, (x1 - x0) as u32, (y1 - y0) as u32);
    encoder.set_color(info.color_type);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    let data: Vec<u8> = pixels
        .chunks_exact(info.line_size)
        .take(y1)
        .skip(y0)
        .flat_map(|row| &row[x0 * channels..x1 * channels])
        .copied()
        .collect();
    writer.write_image_data(&data).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::Target;

    fn node(
        component: &str,
        id: Option<&str>,
        variant: Option<&str>,
        tokens: &[(&str, &str)],
    ) -> TreeNode {
        TreeNode {
            component: component.to_owned(),
            primitive: component.to_owned(),
            id: id.map(str::to_owned),
            variant: variant.map(str::to_owned),
            state: None,
            text: None,
            tokens: tokens
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            layout: vec![],
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            issues: vec![],
            children: vec![],
        }
    }

    fn tree() -> Tree {
        let mut a = node(
            "button",
            Some("a"),
            Some("primary"),
            &[("color", "ink"), ("gap", "space.1")],
        );
        a.issues.push(Issue::Contrast {
            ratio: 3.9,
            min: 4.5,
        });
        let b = node(
            "button",
            None,
            Some("primary"),
            &[("color", "ink"), ("gap", "space.2")],
        );
        let c = node("button", None, Some("ghost"), &[("color", "dim")]);
        let mut bar = node("bar", Some("bar"), None, &[]);
        bar.children = vec![a, b, c];
        let mut page = node("page", None, None, &[]);
        page.children = vec![bar];
        Tree {
            cell: Cell {
                target: Target::Screen("home".to_owned()),
                breakpoint: "desktop".to_owned(),
                theme: "dark".to_owned(),
            },
            nodes: vec![page],
        }
    }

    #[test]
    fn l1_prints_what_every_instance_of_a_kind_shares_once() {
        assert_eq!(
            tree().text(Level::L1),
            "screens/home/desktop/dark\n\
             page\n\
             \x20 bar#bar\n\
             \x20   button#a variant=primary gap={space.1}\n\
             \x20   button variant=primary gap={space.2}\n\
             \x20   button variant=ghost color={dim}\n\
             styles:\n\
             button variant=primary: color={ink}\n\
             issues:\n\
             button#a: contrast 3.9:1 < 4.5\n"
        );
    }

    #[test]
    fn a_scope_shows_a_subtree_a_depth_or_only_the_issues() {
        let tree = tree();
        let scope = |node: Option<&str>, depth, issues_only| Scope {
            node: node.map(str::to_owned),
            depth,
            issues_only,
            ..Scope::default()
        };
        assert_eq!(
            tree.outline(Level::L0, &scope(None, Some(2), false))
                .unwrap(),
            "screens/home/desktop/dark depth=2\npage\n  bar#bar +3\nissues:\nbutton#a: contrast 3.9:1 < 4.5\n"
        );
        assert_eq!(
            tree.outline(Level::L1, &scope(Some("a"), None, false))
                .unwrap(),
            "screens/home/desktop/dark node=a\nbutton#a variant=primary color={ink} gap={space.1}\nissues:\nbutton#a: contrast 3.9:1 < 4.5\n"
        );
        assert_eq!(
            tree.outline(Level::L1, &scope(None, None, true)).unwrap(),
            "screens/home/desktop/dark issues\nissues:\nbutton#a: contrast 3.9:1 < 4.5\n"
        );
        assert_eq!(
            tree.outline(Level::L0, &scope(Some("nope"), None, false)),
            None
        );
    }

    #[test]
    fn a_match_shows_each_outermost_node_of_a_component_variant_and_state() {
        let tree = tree();
        let buttons = |variant: Option<&str>| Scope {
            component: Some("button".to_owned()),
            variant: variant.map(str::to_owned),
            ..Scope::default()
        };
        assert_eq!(
            tree.outline(Level::L1, &buttons(Some("primary"))).unwrap(),
            "screens/home/desktop/dark match=button match_variant=primary\n\
             button#a variant=primary gap={space.1}\n\
             button variant=primary gap={space.2}\n\
             styles:\n\
             button variant=primary: color={ink}\n\
             issues:\n\
             button#a: contrast 3.9:1 < 4.5\n"
        );
        assert_eq!(
            tree.outline(Level::L0, &buttons(Some("ghost"))).unwrap(),
            "screens/home/desktop/dark match=button match_variant=ghost\nbutton\n"
        );
        let outer = Scope {
            component: Some("bar".to_owned()),
            depth: Some(1),
            ..Scope::default()
        };
        assert_eq!(
            tree.outline(Level::L0, &outer).unwrap(),
            "screens/home/desktop/dark match=bar depth=1\nbar#bar +3\nissues:\nbutton#a: contrast 3.9:1 < 4.5\n"
        );
    }
}

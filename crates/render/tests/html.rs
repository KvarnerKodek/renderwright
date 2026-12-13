use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use renderwright_render::{Cell, Error, Target, html, matrix};
use renderwright_spec::{
    Breakpoint, COUNT_PROPS, Component, DESIGN_PROPS, LAYOUT_PROPS, Node, Props, Scalar, Screen,
    Spec, TokenGroup, load, validate,
};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/application")
        .join(name)
}

fn minimal() -> Spec {
    load(&example("minimal")).unwrap()
}

fn cell(target: Target, breakpoint: &str, theme: &str) -> Cell {
    Cell {
        target,
        breakpoint: breakpoint.to_owned(),
        theme: theme.to_owned(),
    }
}

fn screen(name: &str) -> Target {
    Target::Screen(name.to_owned())
}

fn component(name: &str, variant: Option<&str>, state: Option<&str>) -> Target {
    Target::Component {
        name: name.to_owned(),
        variant: variant.map(str::to_owned),
        state: state.map(str::to_owned),
    }
}

fn ids(spec: &Spec) -> Vec<String> {
    matrix(spec).iter().map(ToString::to_string).collect()
}

fn props(pairs: &[(&str, &str)]) -> Props {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), Scalar::Str(v.to_string())))
        .collect()
}

/// The `:root` custom properties and every other declaration, from the stylesheet and style attributes.
struct Css {
    vars: Vec<(String, String)>,
    declarations: Vec<(String, String)>,
    selectors: Vec<String>,
}

fn css(doc: &str) -> Css {
    let style = doc.split_once("<style>\n").unwrap().1;
    let style = style.split_once("</style>").unwrap().0;
    let mut out = Css {
        vars: Vec::new(),
        declarations: Vec::new(),
        selectors: Vec::new(),
    };
    for rule in style.lines() {
        let rule = match rule.strip_prefix("@media ") {
            Some(media) => media.split_once('{').unwrap().1.strip_suffix('}').unwrap(),
            None => rule,
        };
        let (selector, body) = rule.split_once('{').unwrap();
        let body = body.strip_suffix('}').unwrap();
        let pairs = body.split(';').filter(|d| !d.is_empty()).map(|d| {
            let (p, v) = d.split_once(':').unwrap();
            (p.to_owned(), v.to_owned())
        });
        if selector == ":root" {
            out.vars.extend(pairs);
        } else {
            out.selectors.push(selector.to_owned());
            out.declarations.extend(pairs);
        }
    }
    for attr in doc.split(" style=\"").skip(1) {
        let body = attr.split_once('"').unwrap().0;
        for d in body.split(';') {
            let (p, v) = d.split_once(':').unwrap();
            out.declarations.push((p.to_owned(), v.to_owned()));
        }
    }
    out
}

/// Values of the base stylesheet, which no spec sets.
const BASE: &[&str] = &[
    "border-box",
    "0",
    "inherit",
    "none",
    "block",
    "100%",
    "flex",
    "inline-flex",
    "grid",
    "row",
    "column",
    "center",
    "pointer",
    "transparent",
    "1/1",
    "cover",
    "flex-end",
    "var(--rw_scrim)",
    "auto",
    "collapse",
    "start",
    "top",
    "inset 0 -2px currentColor",
    "ui-monospace,monospace",
    "pre",
    "1em",
    "vertical",
    ".5em",
    "2em",
    "inset 0 0 0 1px currentColor",
    "radial-gradient(circle at .5em,currentColor .3em,transparent .32em)",
    "radial-gradient(circle at 1.5em,Canvas .3em,currentColor .32em)",
    "currentColor",
    "not-allowed",
    "rgb(0 0 0/.5)",
    "fixed",
    "1",
    "fit-content",
    "calc(100% - 2em)",
    "100vmax solid var(--rw_scrim)",
    "relative",
    "hidden",
    "color-mix(in srgb,currentColor 20%,transparent)",
    "absolute",
    "0 auto 0 0",
];

/// Values that are not design values: the base stylesheet's, layout keywords and column counts.
fn structural() -> BTreeSet<String> {
    let mut values: BTreeSet<String> = BASE.iter().map(|v| v.to_string()).collect();
    for (_, words) in LAYOUT_PROPS {
        values.extend(words.iter().map(|w| w.to_string()));
        values.extend(words.iter().map(|w| format!("space-{w}")));
    }
    let (_, min, max) = COUNT_PROPS.iter().find(|(k, ..)| *k == "columns").unwrap();
    values.extend((*min..=*max).map(|n| format!("repeat({n},minmax(0,1fr))")));
    values.insert("var()".into());
    values.insert("repeat(auto-fit,minmax(min(var(),100%),1fr))".into());
    values.insert("2px solid var()".into());
    values
}

/// Every design value outside `:root` is a `var()` of a token, and every `:root` property is a token.
fn assert_token_only(doc: &str, theme: &TokenGroup) {
    let Css {
        vars, declarations, ..
    } = css(doc);
    let tokens: BTreeSet<String> = theme
        .resolved()
        .iter()
        .map(|t| format!("--rw-{}", t.path.replace('.', "\\.").replace(' ', "\\20 ")))
        .collect();
    let defined: BTreeSet<&str> = vars.iter().map(|(name, _)| name.as_str()).collect();
    for (name, _) in &vars {
        let token = name.strip_suffix("\\.\\$letterSpacing").unwrap_or(name);
        assert!(tokens.contains(token), "{name} is no token");
    }
    assert_eq!(
        tokens
            .iter()
            .filter(|t| !defined.contains(t.as_str()))
            .count(),
        0,
        "every token becomes a custom property"
    );
    let structural = structural();
    for (property, value) in &declarations {
        if structural.contains(value) {
            continue;
        }
        let mut skeleton = String::new();
        let mut rest = value.as_str();
        while let Some((before, after)) = rest.split_once("var(") {
            let (var, after) = after.split_once(')').unwrap();
            assert!(defined.contains(var), "{property}:{value} names no token");
            skeleton.push_str(before);
            skeleton.push_str("var()");
            rest = after;
        }
        skeleton.push_str(rest);
        assert!(
            structural.contains(&skeleton),
            "{property}:{value} is a literal no token produced"
        );
    }
}

#[test]
fn matrix_enumerates_every_component_state_and_screen() {
    let spec = minimal();
    let cells = ids(&spec);
    assert_eq!(cells.len(), (2 * 2 + 1 + 1) * 2 * 2);
    assert_eq!(
        cells[..5],
        [
            "components/button/primary/default/desktop/dark",
            "components/button/primary/default/desktop/light",
            "components/button/primary/default/mobile/dark",
            "components/button/primary/default/mobile/light",
            "components/button/primary/disabled/desktop/dark",
        ]
    );
    assert!(cells.contains(&"components/button/secondary/disabled/mobile/light".to_owned()));
    assert!(cells.contains(&"components/card/-/-/desktop/dark".to_owned()));
    assert_eq!(cells.last().unwrap(), "screens/home/mobile/light");
    let unique: BTreeSet<_> = cells.iter().collect();
    assert_eq!(unique.len(), cells.len());
}

#[test]
fn matrix_grows_with_the_spec() {
    let base = minimal();
    let before = matrix(&base).len();

    let mut spec = base.clone();
    let button = spec.components.get_mut("button").unwrap();
    button
        .variants
        .insert("ghost".into(), props(&[("color", "{color.accent}")]));
    assert_eq!(
        matrix(&spec).len(),
        before + 2 * 2 * 2,
        "a variant adds states × breakpoints × themes"
    );
    assert!(ids(&spec).contains(&"components/button/ghost/disabled/mobile/dark".to_owned()));

    let mut spec = base.clone();
    let button = spec.components.get_mut("button").unwrap();
    button
        .states
        .insert("hover".into(), props(&[("background", "{color.ink}")]));
    assert_eq!(
        matrix(&spec).len(),
        before + 2 * 2 * 2,
        "a state adds variants × breakpoints × themes"
    );

    let mut spec = base.clone();
    let dark = spec.themes["dark"].clone();
    spec.themes.insert("dim".into(), dark);
    assert_eq!(
        matrix(&spec).len(),
        before / 2 * 3,
        "a theme adds a third of the cells"
    );
    assert!(ids(&spec).contains(&"screens/home/desktop/dim".to_owned()));

    let mut spec = base.clone();
    spec.breakpoints.insert(
        "tablet".into(),
        Breakpoint {
            width: 768,
            height: 1024,
        },
    );
    assert_eq!(
        matrix(&spec).len(),
        before / 2 * 3,
        "a breakpoint adds a third of the cells"
    );

    let mut spec = base.clone();
    let home = spec.screens["home"].clone();
    spec.screens.insert("about".into(), home);
    assert_eq!(matrix(&spec).len(), before + 2 * 2);
}

#[test]
fn every_cell_renders_with_tokens_only() {
    let spec = minimal();
    for cell in matrix(&spec) {
        let doc = html(&spec, &cell).unwrap();
        assert_token_only(&doc, &spec.themes[&cell.theme]);
        assert!(doc.contains(&format!("data-rw-theme=\"{}\"", cell.theme)));
        assert!(doc.contains(&format!("data-rw-breakpoint=\"{}\"", cell.breakpoint)));
        let width = spec.breakpoints[&cell.breakpoint].width;
        assert!(doc.contains(&format!(
            "<meta name=\"viewport\" content=\"width={width}\">"
        )));
    }
}

#[test]
fn a_literal_would_be_caught() {
    let spec = minimal();
    let doc = html(&spec, &cell(screen("home"), "desktop", "dark")).unwrap();
    let tampered = doc.replacen("var(--rw-color\\.accent)", "#34e7b8", 1);
    assert_ne!(doc, tampered);
    let caught = std::panic::catch_unwind(|| assert_token_only(&tampered, &spec.themes["dark"]));
    assert!(caught.is_err());
}

#[test]
fn themes_become_custom_properties_from_resolved_tokens() {
    let spec = minimal();
    let dark = css(&html(&spec, &cell(screen("home"), "desktop", "dark")).unwrap()).vars;
    let light = css(&html(&spec, &cell(screen("home"), "desktop", "light")).unwrap()).vars;
    let get = |vars: &[(String, String)], name: &str| {
        vars.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
    };
    assert_eq!(get(&dark, "--rw-color\\.accent").unwrap(), "#34e7b8");
    assert_eq!(get(&light, "--rw-color\\.accent").unwrap(), "#0b7a5e");
    assert_eq!(get(&dark, "--rw-space\\.2").unwrap(), "8px");
    assert_eq!(
        get(&dark, "--rw-type\\.body").unwrap(),
        "400 16px/1.5 \"Inter\""
    );
    assert_eq!(
        get(&dark, "--rw-type\\.body\\.\\$letterSpacing").unwrap(),
        "normal"
    );
    assert_eq!(get(&dark, "--rw-opacity\\.disabled").unwrap(), "0.5");
    assert_eq!(get(&dark, "--rw-color\\.surface"), None);
    assert_eq!(get(&light, "--rw-color\\.surface").unwrap(), "#ffffff");
}

const EVERY_TYPE: &str = r##"{
  "base": {
    "$type": "color",
    "ink": { "$value": "#f4f4f2" },
    "link": { "$value": "{base.ink}" }
  },
  "size": { "$type": "dimension", "s": { "$value": { "value": 0.5, "unit": "rem" } } },
  "font": {
    "family": { "$type": "fontFamily", "$value": ["Inter", "Say \"hi\"</style>"] },
    "weight": { "$type": "fontWeight", "$value": "semi-bold" },
    "body": {
      "$type": "typography",
      "$value": {
        "fontFamily": "{font.family}",
        "fontSize": "{size.s}",
        "fontWeight": "{font.weight}",
        "letterSpacing": { "value": 1, "unit": "px" },
        "lineHeight": 1.25
      }
    }
  },
  "ease": { "$type": "cubicBezier", "$value": [0.2, 0, 0.4, 1] },
  "fade": {
    "$type": "transition",
    "$value": {
      "duration": { "value": 200, "unit": "ms" },
      "delay": { "value": 0, "unit": "s" },
      "timingFunction": "{ease}"
    }
  },
  "line": {
    "$type": "border",
    "$value": { "color": "{base.ink}", "width": { "value": 1, "unit": "px" }, "style": "dashed" }
  },
  "lift": {
    "$type": "shadow",
    "$value": [
      { "color": "#00000080", "offsetX": { "value": 0, "unit": "px" }, "offsetY": { "value": 2, "unit": "px" },
        "blur": { "value": 4, "unit": "px" }, "spread": { "value": 0, "unit": "px" } },
      { "color": "#000", "offsetX": { "value": 1, "unit": "px" }, "offsetY": { "value": 1, "unit": "px" },
        "blur": { "value": 0, "unit": "px" }, "spread": { "value": 0, "unit": "px" }, "inset": true }
    ]
  },
  "fill": {
    "$type": "gradient",
    "$value": [{ "color": "#000", "position": 0 }, { "color": "{base.ink}", "position": 0.5 }]
  },
  "half": { "$type": "number", "$value": 0.5 },
  "a b": { "$type": "duration", "$value": { "value": 1, "unit": "s" } }
}"##;

/// A spec whose only theme holds one token of every DTCG type and whose `probe` sets every design prop.
fn every_type() -> Spec {
    let mut spec = minimal();
    let theme: TokenGroup = serde_json::from_str(EVERY_TYPE).unwrap();
    spec.themes = [("only".to_owned(), theme)].into_iter().collect();
    spec.components.clear();
    spec.screens.clear();
    let refs: Vec<(&str, &str)> = DESIGN_PROPS
        .iter()
        .map(|(prop, kind)| {
            let token = match kind.to_string().as_str() {
                "color" => "{base.link}",
                "dimension" => "{size.s}",
                "typography" => "{font.body}",
                "shadow" => "{lift}",
                "border" => "{line}",
                "number" => "{half}",
                other => panic!("no probe token of type {other}"),
            };
            (*prop, token)
        })
        .collect();
    spec.components.insert(
        "probe".into(),
        Component {
            primitive: "stack".into(),
            props: props(&refs),
            variants: Default::default(),
            states: Default::default(),
            variant_states: Default::default(),
            at: Default::default(),
            children: Default::default(),
            mantine: None,
        },
    );
    assert_eq!(validate(&spec), vec![]);
    spec
}

#[test]
fn every_token_type_formats_as_css() {
    let spec = every_type();
    let doc = html(
        &spec,
        &cell(component("probe", None, None), "desktop", "only"),
    )
    .unwrap();
    assert!(!doc.contains("</style>\"") && doc.matches("</style>").count() == 1);
    let vars = css(&doc).vars;
    let want = [
        ("--rw-base\\.ink", "#f4f4f2"),
        ("--rw-base\\.link", "#f4f4f2"),
        ("--rw-size\\.s", "0.5rem"),
        (
            "--rw-font\\.family",
            "\"Inter\",\"Say \\\"hi\\\"\\3c /style\\3e \"",
        ),
        ("--rw-font\\.weight", "600"),
        (
            "--rw-font\\.body",
            "600 0.5rem/1.25 \"Inter\",\"Say \\\"hi\\\"\\3c /style\\3e \"",
        ),
        ("--rw-font\\.body\\.\\$letterSpacing", "1px"),
        ("--rw-ease", "cubic-bezier(0.2,0,0.4,1)"),
        ("--rw-fade", "200ms cubic-bezier(0.2,0,0.4,1) 0s"),
        ("--rw-line", "1px dashed #f4f4f2"),
        (
            "--rw-lift",
            "0px 2px 4px 0px #00000080,inset 1px 1px 0px 0px #000",
        ),
        ("--rw-fill", "linear-gradient(#000 0%,#f4f4f2 50%)"),
        ("--rw-half", "0.5"),
        ("--rw-a\\20 b", "1s"),
    ];
    let got: Vec<(&str, &str)> = vars.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    assert_eq!(got, want);
    assert_token_only(&doc, &spec.themes["only"]);
}

#[test]
fn every_design_prop_becomes_css() {
    let spec = every_type();
    let doc = html(
        &spec,
        &cell(component("probe", None, None), "desktop", "only"),
    )
    .unwrap();
    let rule = doc
        .lines()
        .find(|l| l.starts_with("[data-rw-component=\"probe\"]{"))
        .unwrap();
    assert_eq!(
        rule,
        "[data-rw-component=\"probe\"]{color:var(--rw-base\\.link);background:var(--rw-base\\.link);\
         padding:var(--rw-size\\.s);margin:var(--rw-size\\.s);gap:var(--rw-size\\.s);\
         border-radius:var(--rw-size\\.s);font:var(--rw-font\\.body);\
         letter-spacing:var(--rw-font\\.body\\.\\$letterSpacing);box-shadow:var(--rw-lift);\
         border:var(--rw-line);opacity:var(--rw-half);\
         grid-template-columns:repeat(auto-fit,minmax(min(var(--rw-size\\.s),100%),1fr));\
         --rw_scrim:var(--rw-base\\.link);width:var(--rw-size\\.s);\
         border-left:2px solid var(--rw-base\\.link)}"
    );
}

#[test]
fn states_are_forced_by_data_attributes() {
    let spec = minimal();
    let target = component("button", Some("secondary"), Some("disabled"));
    let doc = html(&spec, &cell(target, "mobile", "light")).unwrap();
    assert!(doc.contains(
        "[data-rw-component=\"button\"][data-rw-state=\"disabled\"]{opacity:var(--rw-opacity\\.disabled)}"
    ));
    assert!(doc.contains(
        "<button data-rw-component=\"button\" data-rw-primitive=\"button\" data-rw-variant=\"secondary\" \
         data-rw-state=\"disabled\""
    ));
    let selectors = css(&doc).selectors.join(",");
    for pseudo in [
        ":hover",
        ":focus",
        ":active",
        ":disabled",
        ":checked",
        ":visited",
    ] {
        assert!(!selectors.contains(pseudo), "{pseudo} in {selectors}");
    }
    let rules: Vec<_> = doc
        .lines()
        .filter(|l| l.starts_with("[data-rw-component=\"button\"]"))
        .collect();
    let variant = rules
        .iter()
        .position(|r| r.contains("[data-rw-variant="))
        .unwrap();
    let state = rules
        .iter()
        .position(|r| r.contains("[data-rw-state="))
        .unwrap();
    assert!(variant < state, "a state overrides its variant");
}

#[test]
fn elements_carry_their_component_variant_state_and_token_refs() {
    let spec = minimal();
    let doc = html(&spec, &cell(screen("home"), "desktop", "dark")).unwrap();
    let body = doc.split_once("<body").unwrap().1;
    assert_eq!(
        body,
        " data-rw-screen=\"home\">\n\
         <div data-rw-component=\"card\" data-rw-primitive=\"stack\" data-rw-id=\"hero\" \
         data-rw-tokens=\"{&quot;gap&quot;:&quot;space.4&quot;,&quot;padding&quot;:&quot;space.4&quot;,\
         &quot;background&quot;:&quot;color.bg&quot;,&quot;color&quot;:&quot;color.ink&quot;,\
         &quot;radius&quot;:&quot;radius.md&quot;}\">\
         <h1 data-rw-component=\"heading\" data-rw-primitive=\"heading\">Minimal example</h1>\
         <a data-rw-component=\"button\" data-rw-primitive=\"button\" data-rw-id=\"cta\" \
         data-rw-variant=\"primary\" data-rw-tokens=\"{&quot;padding&quot;:&quot;space.2&quot;,\
         &quot;radius&quot;:&quot;radius.md&quot;,&quot;typography&quot;:&quot;type.body&quot;,\
         &quot;background&quot;:&quot;color.accent&quot;,&quot;color&quot;:&quot;color.bg&quot;}\" \
         href=\"/start\">Get started</a></div>\n</body>\n</html>\n"
    );
}

#[test]
fn node_props_style_the_node_and_primitives_map_to_elements() {
    let mut spec = minimal();
    let node = |component: &str, text: Option<&str>, props: Props| Node {
        id: None,
        component: component.into(),
        variant: None,
        state: None,
        text: text.map(str::to_owned),
        select: None,
        props,
        at: Default::default(),
        children: Vec::new(),
    };
    let mut layout = props(&[
        ("gap", "{space.2}"),
        ("direction", "row"),
        ("justify", "between"),
        ("align", "start"),
        ("wrap", "wrap"),
    ]);
    layout.insert("columns".into(), Scalar::Int(3));
    let mut input = props(&[
        ("type", "email"),
        ("placeholder", "you@example.com"),
        ("label", "Email"),
    ]);
    input.insert("color".into(), Scalar::Str("{color.ink}".into()));
    let body = vec![Node {
        children: vec![
            node("input", Some("a@b.c"), input),
            node("media", Some("Poster"), props(&[("src", "poster.png")])),
            node(
                "link",
                Some("<About & more>"),
                props(&[("href", "/about?a=1&b=\"2\""), ("decoration", "none")]),
            ),
            node("badge", Some("New"), props(&[("case", "uppercase")])),
            node("nav", None, Props::new()),
            node("text", Some("Body"), Props::new()),
        ],
        ..node("grid", None, layout)
    }];
    spec.screens.insert(
        "kit".into(),
        Screen {
            title: "Kit".into(),
            body,
        },
    );
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("kit"), "mobile", "light")).unwrap();
    assert_token_only(&doc, &spec.themes["light"]);
    let body = doc.split_once("<body data-rw-screen=\"kit\">\n").unwrap().1;
    assert_eq!(
        body,
        "<div data-rw-component=\"grid\" data-rw-primitive=\"grid\" data-rw-tokens=\"{&quot;gap&quot;:&quot;space.2&quot;}\" \
         style=\"gap:var(--rw-space\\.2);flex-direction:row;justify-content:space-between;align-items:start;flex-wrap:wrap;\
         grid-template-columns:repeat(3,minmax(0,1fr))\">\
         <input data-rw-component=\"input\" data-rw-primitive=\"input\" data-rw-tokens=\"{&quot;color&quot;:&quot;color.ink&quot;}\" \
         type=\"email\" placeholder=\"you@example.com\" aria-label=\"Email\" value=\"a@b.c\" style=\"color:var(--rw-color\\.ink)\">\
         <img data-rw-component=\"media\" data-rw-primitive=\"media\" src=\"poster.png\" alt=\"Poster\">\
         <a data-rw-component=\"link\" data-rw-primitive=\"link\" href=\"/about?a=1&amp;b=&quot;2&quot;\" style=\"text-decoration:none\">&lt;About &amp; more&gt;</a>\
         <span data-rw-component=\"badge\" data-rw-primitive=\"badge\" style=\"text-transform:uppercase\">New</span>\
         <nav data-rw-component=\"nav\" data-rw-primitive=\"nav\"></nav>\
         <p data-rw-component=\"text\" data-rw-primitive=\"text\">Body</p></div>\n</body>\n</html>\n"
    );
}

#[test]
fn media_with_children_lays_them_over_the_image() {
    let mut spec = minimal();
    let text = Node {
        id: None,
        component: "text".into(),
        variant: None,
        state: None,
        text: Some("Over".into()),
        select: None,
        props: Props::new(),
        at: Default::default(),
        children: Vec::new(),
    };
    let media = Node {
        component: "media".into(),
        text: Some("Poster".into()),
        select: None,
        props: props(&[("src", "poster.png"), ("scrim", "{color.bg}")]),
        children: vec![text.clone()],
        ..text
    };
    spec.screens.insert(
        "kit".into(),
        Screen {
            title: "Kit".into(),
            body: vec![media],
        },
    );
    spec.page = Some("card".into());
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("kit"), "mobile", "light")).unwrap();
    assert_token_only(&doc, &spec.themes["light"]);
    let body = doc
        .split_once("<body data-rw-screen=\"kit\" data-rw-component=\"card\">\n")
        .unwrap()
        .1;
    assert_eq!(
        body,
        "<div data-rw-component=\"media\" data-rw-primitive=\"media\" data-rw-tokens=\"{&quot;scrim&quot;:&quot;color.bg&quot;}\" \
         style=\"--rw_scrim:var(--rw-color\\.bg)\"><img src=\"poster.png\" alt=\"Poster\"><div data-rw-overlay>\
         <p data-rw-component=\"text\" data-rw-primitive=\"text\">Over</p></div></div>\n</body>\n</html>\n"
    );
}

#[test]
fn a_left_border_token_renders_only_on_the_node_that_sets_it() {
    let mut spec = minimal();
    let node = |id: &str, props: Props| Node {
        id: Some(id.into()),
        component: "card".into(),
        variant: None,
        state: None,
        text: None,
        select: None,
        props,
        at: Default::default(),
        children: Vec::new(),
    };
    let body = vec![
        node("active", props(&[("borderLeft", "{color.accent}")])),
        node("inactive", Props::new()),
    ];
    spec.screens.insert(
        "kit".into(),
        Screen {
            title: "Kit".into(),
            body,
        },
    );
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("kit"), "mobile", "light")).unwrap();
    assert_token_only(&doc, &spec.themes["light"]);
    let body = doc.split_once("<body data-rw-screen=\"kit\">\n").unwrap().1;
    let (active, inactive) = body.split_once('\n').unwrap();
    assert!(active.contains("data-rw-id=\"active\""));
    assert!(active.contains("style=\"border-left:2px solid var(--rw-color\\.accent)\""));
    assert!(inactive.contains("data-rw-id=\"inactive\""));
    assert!(!inactive.contains("border-left"));
}

#[test]
fn a_progress_node_carries_its_value_into_its_fill() {
    let mut spec = minimal();
    let mut value = Props::new();
    value.insert("value".into(), Scalar::Int(60));
    let node = Node {
        id: None,
        component: "progress".into(),
        variant: None,
        state: None,
        text: None,
        select: None,
        props: value,
        at: Default::default(),
        children: Vec::new(),
    };
    spec.screens.insert(
        "kit".into(),
        Screen {
            title: "Kit".into(),
            body: vec![node],
        },
    );
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("kit"), "mobile", "light")).unwrap();
    let body = doc.split_once("<body data-rw-screen=\"kit\">\n").unwrap().1;
    assert_eq!(
        body,
        "<div data-rw-component=\"progress\" data-rw-primitive=\"progress\" role=\"progressbar\" \
         aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"60\">\
         <div data-rw-fill style=\"width:60%\"></div></div>\n</body>\n</html>\n"
    );
}

#[test]
fn rendering_is_deterministic() {
    let spec = minimal();
    for cell in matrix(&spec) {
        assert_eq!(html(&spec, &cell), html(&spec.clone(), &cell));
    }
}

#[test]
fn unknown_cells_are_errors() {
    let spec = minimal();
    let cases = [
        (cell(screen("about"), "desktop", "dark"), "screen", "about"),
        (
            cell(screen("home"), "tablet", "dark"),
            "breakpoint",
            "tablet",
        ),
        (cell(screen("home"), "desktop", "dim"), "theme", "dim"),
        (
            cell(component("badge", None, None), "desktop", "dark"),
            "component",
            "badge",
        ),
        (
            cell(component("button", Some("ghost"), None), "desktop", "dark"),
            "variant",
            "ghost",
        ),
        (
            cell(component("button", None, Some("hover")), "desktop", "dark"),
            "state",
            "hover",
        ),
    ];
    for (cell, kind, name) in cases {
        let err = html(&spec, &cell).unwrap_err();
        assert_eq!(
            err,
            Error {
                kind,
                name: name.to_owned()
            }
        );
        assert_eq!(err.to_string(), format!("no {kind} `{name}` in the spec"));
    }
}

#[test]
fn a_variant_state_gets_its_own_rule() {
    let spec = load(&example("layout")).unwrap();
    let target = Target::Component {
        name: "button".into(),
        variant: Some("secondary".into()),
        state: Some("hover".into()),
    };
    let doc = html(&spec, &cell(target, "desktop", "dark")).unwrap();
    let rules: Vec<_> = doc.lines().collect();
    assert!(rules.contains(
        &"[data-rw-component=\"button\"][data-rw-variant=\"secondary\"][data-rw-state=\"hover\"]\
          {border:var(--rw-border\\.accent);color:var(--rw-color\\.accent)}"
    ));
    assert!(rules.contains(
        &"[data-rw-component=\"button\"][data-rw-variant=\"primary\"][data-rw-state=\"hover\"]\
          {opacity:var(--rw-opacity\\.hover)}"
    ));
    assert!(!doc.contains("[data-rw-component=\"button\"][data-rw-state=\"hover\"]{"));
}

fn responsive(at: &[(&str, &str, i64)]) -> Spec {
    let mut spec = minimal();
    spec.breakpoints = [
        ("phone", 390, 844),
        ("tablet", 834, 1194),
        ("desktop", 1280, 800),
    ]
    .into_iter()
    .map(|(name, width, height)| (name.to_owned(), Breakpoint { width, height }))
    .collect();
    let mut base = props(&[("direction", "row")]);
    base.insert("columns".into(), Scalar::Int(3));
    let mut overrides = indexmap::IndexMap::<String, Props>::new();
    for (breakpoint, direction, columns) in at {
        let layer = overrides.entry(breakpoint.to_string()).or_default();
        if !direction.is_empty() {
            layer.insert("direction".into(), Scalar::Str(direction.to_string()));
        }
        layer.insert("columns".into(), Scalar::Int(*columns));
    }
    let node = Node {
        id: None,
        component: "grid".into(),
        variant: None,
        state: None,
        text: None,
        select: None,
        props: base,
        at: overrides,
        children: Vec::new(),
    };
    spec.screens.insert(
        "home".into(),
        Screen {
            title: "Home".into(),
            body: vec![node],
        },
    );
    assert_eq!(validate(&spec), vec![]);
    spec
}

fn stylesheet(doc: &str) -> &str {
    let style = doc.split_once("<style>\n").unwrap().1;
    style.split_once("</style>").unwrap().0
}

#[test]
fn breakpoint_override_applies_to_its_band_only() {
    let spec = responsive(&[("phone", "column", 1)]);
    let phone = html(&spec, &cell(screen("home"), "phone", "light")).unwrap();
    let desktop = html(&spec, &cell(screen("home"), "desktop", "light")).unwrap();
    for doc in [&phone, &desktop] {
        let body = doc.split_once("<body").unwrap().1;
        assert!(body.contains("data-rw-at=\"n0\""), "{body}");
        assert!(!body.contains("style=\""), "{body}");
        assert!(
            stylesheet(doc).ends_with(
                "\n[data-rw-at=\"n0\"]{flex-direction:row;grid-template-columns:repeat(3,minmax(0,1fr))}\n\
                 @media (max-width:833.98px){[data-rw-at=\"n0\"]{flex-direction:column;grid-template-columns:repeat(1,minmax(0,1fr))}}\n"
            ),
            "{}",
            stylesheet(doc)
        );
        assert!(!stylesheet(doc).contains("min-width:1280px"));
    }
    assert_eq!(stylesheet(&phone), stylesheet(&desktop));
    assert!(phone.contains("content=\"width=390\""));
    assert!(desktop.contains("content=\"width=1280\""));
    assert_eq!(
        phone.split_once("<body").unwrap().1,
        desktop.split_once("<body").unwrap().1
    );
    assert_token_only(&phone, &spec.themes["light"]);
}

#[test]
fn a_row_with_a_direction_stacks_its_cells() {
    let mut spec = responsive(&[]);
    let body = serde_json::from_value(serde_json::json!([
        {"component": "table", "children": [
            {"component": "row", "at": {"phone": {"direction": "column"}}, "children": [
                {"component": "cell", "text": "sample", "props": {"header": true}},
                {"component": "cell", "text": "ok"},
            ]},
            {"component": "row", "children": [{"component": "cell", "text": "plain"}]},
        ]},
    ]))
    .unwrap();
    spec.screens.get_mut("home").unwrap().body = body;
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("home"), "phone", "light")).unwrap();
    assert!(
        stylesheet(&doc).ends_with(
            "\n@media (max-width:833.98px){[data-rw-at=\"n1\"]{display:flex;flex-direction:column}}\n"
        ),
        "{}",
        stylesheet(&doc)
    );
}

#[test]
fn breakpoint_bands_between_and_above() {
    let tablet = html(
        &responsive(&[("tablet", "", 2)]),
        &cell(screen("home"), "tablet", "light"),
    )
    .unwrap();
    assert!(stylesheet(&tablet).ends_with(
        "\n@media (min-width:834px) and (max-width:1279.98px){[data-rw-at=\"n0\"]{grid-template-columns:repeat(2,minmax(0,1fr))}}\n"
    ));
    let desktop = html(
        &responsive(&[("desktop", "", 2)]),
        &cell(screen("home"), "desktop", "light"),
    )
    .unwrap();
    assert!(stylesheet(&desktop).ends_with(
        "\n@media (min-width:1280px){[data-rw-at=\"n0\"]{grid-template-columns:repeat(2,minmax(0,1fr))}}\n"
    ));
}

#[test]
fn component_override_follows_its_variant_and_state_rules() {
    let mut spec = minimal();
    let card = spec.components.get_mut("card").unwrap();
    card.at.insert("mobile".into(), props(&[("width", "full")]));
    card.at["mobile"].insert("hidden".into(), Scalar::Bool(true));
    card.at
        .insert("desktop".into(), props(&[("width", "{space.4}")]));
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("home"), "desktop", "light")).unwrap();
    assert_token_only(&doc, &spec.themes["light"]);
    let rules: Vec<_> = stylesheet(&doc).lines().collect();
    let card = rules
        .iter()
        .position(|r| r.starts_with("[data-rw-component=\"card\"]{"))
        .unwrap();
    assert_eq!(
        rules[card + 1..card + 3],
        [
            "@media (max-width:1279.98px){[data-rw-component=\"card\"]{width:100%;display:none}}",
            "@media (min-width:1280px){[data-rw-component=\"card\"]{width:var(--rw-space\\.4)}}",
        ]
    );
}

#[test]
fn node_overrides_are_as_specific_as_the_variant_and_state_they_follow() {
    let mut spec = minimal();
    let node = Node {
        id: None,
        component: "button".into(),
        variant: Some("primary".into()),
        state: Some("disabled".into()),
        text: Some("Go".into()),
        select: None,
        props: props(&[("background", "{color.ink}")]),
        at: [("mobile".to_owned(), props(&[("background", "{color.bg}")]))].into(),
        children: Vec::new(),
    };
    spec.screens.get_mut("home").unwrap().body = vec![node];
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("home"), "mobile", "light")).unwrap();
    let selector = "[data-rw-at=\"n0\"][data-rw-variant=\"primary\"][data-rw-state=\"disabled\"]";
    assert!(stylesheet(&doc).ends_with(&format!(
        "\n{selector}{{background:var(--rw-color\\.ink)}}\n\
         @media (max-width:1279.98px){{{selector}{{background:var(--rw-color\\.bg)}}}}\n"
    )));
}

#[test]
fn tables_tabs_code_and_icons_render_with_their_semantics() {
    let mut spec = minimal();
    let cells =
        |texts: [&str; 2]| texts.map(|t| serde_json::json!({"component": "cell", "text": t}));
    let mut row_header = cells(["sample", "ok"]);
    row_header[0]["props"] = serde_json::json!({"header": true});
    let body = serde_json::from_value(serde_json::json!([
        {"component": "table", "children": [
            {"component": "row", "props": {"header": true}, "children": cells(["Name", "State"])},
            {"component": "row", "children": row_header},
        ]},
        {"component": "tabs", "children": [
            {"component": "tab", "text": "Open", "props": {"active": true}},
            {"component": "tab", "text": "Closed"},
        ]},
        {"component": "code", "text": "a < b", "props": {"typography": "{type.body}"}},
        {"component": "icon", "props": {"icon": "check", "label": "Done"}},
        {"component": "icon", "props": {"icon": "player-play-filled"}},
    ]))
    .unwrap();
    spec.screens.insert(
        "kit".into(),
        Screen {
            title: "Kit".into(),
            body,
        },
    );
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("kit"), "mobile", "light")).unwrap();
    assert_token_only(&doc, &spec.themes["light"]);
    let el = |tag: &str, primitive: &str| {
        format!("<{tag} data-rw-component=\"{primitive}\" data-rw-primitive=\"{primitive}\"")
    };
    let (td, th, tr) = (el("td", "cell"), el("th", "cell"), el("tr", "row"));
    let table = format!(
        "{}><thead>{tr}>{th} scope=\"col\">Name</th>{th} scope=\"col\">State</th></tr></thead>\
         <tbody>{tr}>{th} scope=\"row\">sample</th>{td}>ok</td></tr></tbody></table>",
        el("table", "table")
    );
    let tab = el("button", "tab");
    let tabs = format!(
        "{} role=\"tablist\">{tab} type=\"button\" role=\"tab\" aria-selected=\"true\">Open</button>\
         {tab} type=\"button\" role=\"tab\" aria-selected=\"false\">Closed</button></div>",
        el("div", "tabs")
    );
    let code = "<code>a &lt; b</code></pre>";
    let icon = format!(
        "{} data-rw-icon=\"check\" role=\"img\" aria-label=\"Done\"><svg xmlns=\"http://www.w3.org/2000/svg\" \
         viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\"><path d=\"M5 12l5 5l10 -10\"/></svg></span>",
        el("span", "icon")
    );
    let filled = "data-rw-icon=\"player-play-filled\" aria-hidden=\"true\"><svg xmlns=\"http://www.w3.org/2000/svg\" \
                  viewBox=\"0 0 24 24\" fill=\"currentColor\"><path d=";
    for part in [&table, &tabs, code, &icon, filled] {
        assert!(doc.contains(part), "{part} not in {doc}");
    }
    assert!(doc.contains(&format!("{} data-rw-tokens=", el("pre", "code"))));
    let body = &mut spec.screens.get_mut("kit").unwrap().body;
    body[4]
        .props
        .insert("icon".into(), Scalar::Str("unicorn".into()));
    body[0].children[0].props.clear();
    body[0].children[1].children[0].props.clear();
    let problems: Vec<_> = validate(&spec).iter().map(|d| d.path.clone()).collect();
    assert_eq!(problems, ["body[0].children", "body[4].props.icon"]);
}

#[test]
fn form_controls_and_modals_render_their_state() {
    let mut spec = minimal();
    let body = serde_json::from_value(serde_json::json!([
        {"component": "checkbox", "text": "Ship it", "props": {"checked": true, "name": "ship"}},
        {"component": "checkbox", "text": "Ship it", "props": {"checked": false}},
        {"component": "switch", "text": "Dark", "props": {"checked": true, "disabled": true}},
        {"component": "select", "text": "Open", "props": {"label": "State", "error": true}},
        {"component": "select", "props": {"placeholder": "Pick one"}},
        {"component": "textarea", "text": "a < b", "props": {"placeholder": "Notes"}},
        {"component": "button", "text": "Go", "props": {"label": "Start a task", "disabled": true}},
        {"component": "button", "text": "Go", "props": {"disabled": true, "href": "/go"}},
        {"component": "input", "props": {"error": true}},
        {"component": "modal", "props": {"label": "Confirm", "background": "{color.bg}"}, "children": [
            {"component": "text", "text": "Sure?"},
        ]},
    ]))
    .unwrap();
    spec.screens.insert(
        "form".into(),
        Screen {
            title: "Form".into(),
            body,
        },
    );
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell(screen("form"), "mobile", "light")).unwrap();
    assert_token_only(&doc, &spec.themes["light"]);
    let el = |tag: &str, primitive: &str| {
        format!("<{tag} data-rw-component=\"{primitive}\" data-rw-primitive=\"{primitive}\"")
    };
    let label = el("label", "checkbox");
    let checked =
        format!("{label}><input type=\"checkbox\" name=\"ship\" checked=\"\">Ship it</label>");
    let unchecked = format!("{label}><input type=\"checkbox\">Ship it</label>");
    let switch = format!(
        "{}><input type=\"checkbox\" role=\"switch\" checked=\"\" disabled=\"\">Dark</label>",
        el("label", "switch")
    );
    let select = el("select", "select");
    let chosen = format!(
        "{select} aria-label=\"State\" aria-invalid=\"true\"><option>Open</option></select>"
    );
    let placeholder =
        format!("{select} placeholder=\"Pick one\"><option>Pick one</option></select>");
    let textarea = format!(
        "{} placeholder=\"Notes\">a &lt; b</textarea>",
        el("textarea", "textarea")
    );
    let modal = format!(
        " role=\"dialog\" aria-modal=\"true\" aria-label=\"Confirm\" \
         style=\"background:var(--rw-color\\.bg)\">{}>Sure?</p></div>",
        el("p", "text")
    );
    let button = " type=\"button\" aria-label=\"Start a task\" disabled=\"\">Go</button>";
    let link = " href=\"/go\" aria-disabled=\"true\">Go</a>";
    let input = format!("{} aria-invalid=\"true\">", el("input", "input"));
    let lit = "input[role=\"switch\"][checked]{background:radial-gradient(circle at 1.5em,Canvas .3em,currentColor .32em)}";
    for part in [
        &checked,
        &unchecked,
        &switch,
        &chosen,
        &placeholder,
        &textarea,
        &modal,
        button,
        link,
        &input,
        lit,
    ] {
        assert!(doc.contains(part), "{part} not in {doc}");
    }
}

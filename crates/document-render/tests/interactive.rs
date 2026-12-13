use std::fs;
use std::path::Path;

use renderwright_document_render::{Cell, Target, html};
use renderwright_spec::{Spec, load};

const TOKENS: &str = r##"{"color":{"$type":"color","ink":{"$value":"#000000"}},"font":{"$type":"fontFamily","ui":{"$value":["-apple-system","Segoe UI","sans-serif"]}},"space":{"$type":"dimension","1":{"$value":{"value":4,"unit":"px"}}},"type":{"$type":"typography","body":{"$value":{"fontFamily":"{font.ui}","fontSize":{"value":15,"unit":"px"},"fontWeight":400,"lineHeight":1.5,"letterSpacing":{"value":0,"unit":"px"}}}}}"##;

fn write(dir: &Path, file: &str, contents: &str) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn spec(fluid: bool) -> Spec {
    let dir = tempfile::tempdir().unwrap();
    let manifest = format!(
        "name: app\nbreakpoints:\n  web:\n    width: 1280\n    height: 800\n    fluid: {fluid}\nthemes:\n- light\npage: page\ncomponents:\n- page\n- views\n- tab\n- bar\n- view\n- fold\n- block\n- more\nscreens:\n- home\n"
    );
    write(dir.path(), "spec.yaml", &manifest);
    write(dir.path(), "tokens/light.tokens.json", TOKENS);
    write(
        dir.path(),
        "components/page.yaml",
        "primitive: stack\nprops:\n  typography: '{type.body}'\n",
    );
    write(
        dir.path(),
        "components/views.yaml",
        "primitive: tabs\nprops:\n  tab: tab\n  tablist: bar\n",
    );
    write(
        dir.path(),
        "components/tab.yaml",
        "primitive: button\nstates:\n  selected:\n    color: '{color.ink}'\n",
    );
    write(
        dir.path(),
        "components/bar.yaml",
        "primitive: stack\nprops:\n  direction: row\n",
    );
    write(dir.path(), "components/view.yaml", "primitive: panel\n");
    write(dir.path(), "components/fold.yaml", "primitive: details\n");
    write(dir.path(), "components/block.yaml", "primitive: pre\n");
    write(
        dir.path(),
        "components/more.yaml",
        "primitive: stack\nprops:\n  basis: '{space.1}'\n  center: inline\n  clip: auto\n  whitespace: nowrap\n  padding_x: '{space.1}'\n  margin_top: '{space.1}'\n",
    );
    let screen = "title: Home\nbody:\n- component: views\n  children:\n  - component: view\n    props:\n      label: \"One\\nsub\"\n    children:\n    - component: text\n      text: \"a\\nb\"\n  - component: view\n    props:\n      label: Two\n- component: fold\n  text: Why\n  props:\n    open: true\n  children:\n  - component: text\n    text: body\n- component: block\n  text: \"x\\n  y\"\n- component: more\n- component: views\n  children:\n  - component: text\n    text: always\n  - component: view\n    props:\n      label: Only\n";
    write(dir.path(), "screens/home.yaml", screen);
    load(dir.path()).unwrap_or_else(|e| panic!("{e}"))
}

fn page(fluid: bool) -> String {
    let cell = Cell {
        target: Target::Screen("home".to_owned()),
        breakpoint: "web".to_owned(),
        theme: "light".to_owned(),
    };
    html(&spec(fluid), &cell).unwrap()
}

#[test]
fn tabs_render_a_button_per_panel_with_the_first_selected_and_the_rest_hidden() {
    let out = page(true);
    assert_eq!(out.matches("<div role=\"tablist\"").count(), 2);
    assert!(out.contains("role=\"tab\" data-rw-component=\"tab\" data-rw-primitive=\"button\" data-rw-state=\"selected\" aria-selected=\"true\">One<br>sub</button>"));
    assert!(out.contains("role=\"tab\" data-rw-component=\"tab\" data-rw-primitive=\"button\" aria-selected=\"false\">Two</button>"));
    assert_eq!(out.matches("role=\"tabpanel\"").count(), 3);
    assert_eq!(
        out.matches(" hidden=\"\"").count(),
        1,
        "only the second panel of the first group is hidden"
    );
}

#[test]
fn content_between_the_tabs_and_the_panels_stays_visible() {
    let out = page(true);
    let always = out.find(">always</p>").expect("always");
    let only = out.find("aria-selected=\"true\">Only").expect("only tab");
    let panel = out.rfind("role=\"tabpanel\"").expect("panel");
    assert!(only < always && always < panel);
    assert_eq!(out.matches(" hidden=\"\"").count(), 1);
}

#[test]
fn the_tab_script_is_added_once_and_only_when_tabs_are_used() {
    assert_eq!(page(true).matches("<script>").count(), 1);
    let mut s = spec(true);
    s.screens["home"].body.retain(|n| n.component != "views");
    let cell = Cell {
        target: Target::Screen("home".to_owned()),
        breakpoint: "web".to_owned(),
        theme: "light".to_owned(),
    };
    assert!(!html(&s, &cell).unwrap().contains("<script>"));
}

#[test]
fn details_and_pre_and_line_breaks_keep_their_content() {
    let out = page(true);
    assert!(out.contains("<details"));
    assert!(out.contains(" open"));
    assert!(out.contains("<summary>Why</summary>"));
    assert!(out.contains("<pre"));
    assert!(out.contains(">x\n  y</pre>"));
    assert!(out.contains(">a<br>b</p>"));
}

#[test]
fn a_fluid_breakpoint_declares_the_device_width() {
    assert!(page(true).contains("content=\"width=device-width,initial-scale=1\""));
    assert!(page(false).contains("content=\"width=1280\""));
}

#[test]
fn generic_font_families_are_not_quoted() {
    let out = page(true);
    assert!(
        out.contains("-apple-system,\"Segoe UI\",sans-serif"),
        "{out}"
    );
}

#[test]
fn the_layout_props_produce_their_declarations() {
    let out = page(true);
    for want in [
        "flex:1 1 var(",
        "min-width:0",
        "overflow:auto",
        "white-space:nowrap",
        "padding-inline:",
        "margin-top:",
    ] {
        assert!(out.contains(want), "no {want}");
    }
}

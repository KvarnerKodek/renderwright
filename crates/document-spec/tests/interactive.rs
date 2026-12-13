use std::fs;
use std::path::Path;

use renderwright_document_spec::{Error, Spec, load, validate};

const TOKENS: &str = r##"{"color":{"$type":"color","ink":{"$value":"#000000"}},"space":{"$type":"dimension","1":{"$value":{"value":4,"unit":"px"}}},"rule":{"$type":"border","thin":{"$value":{"color":"{color.ink}","width":{"value":1,"unit":"px"},"style":"solid"}}},"fade":{"$type":"gradient","sky":{"$value":[{"color":"#000000","position":0},{"color":"#ffffff","position":1}]}}}"##;

fn write(dir: &Path, file: &str, contents: &str) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn spec_dir(tabs: &str, body: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "spec.yaml",
        "name: app\nbreakpoints:\n  web:\n    width: 1280\n    height: 800\n    fluid: true\nthemes:\n- light\ncomponents:\n- views\n- tab\n- bar\n- view\n- more\n- fold\nscreens:\n- home\n",
    );
    write(dir.path(), "tokens/light.tokens.json", TOKENS);
    write(dir.path(), "components/views.yaml", tabs);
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
    write(
        dir.path(),
        "components/more.yaml",
        "primitive: stack\nprops:\n  basis: '{space.1}'\n  maxwidth: '{space.1}'\n  padding_x: '{space.1}'\n  margin_top: '{space.1}'\n  rule_left: '{rule.thin}'\n  gradient: '{fade.sky}'\n  center: inline\n  clip: auto\n  whitespace: nowrap\n",
    );
    write(dir.path(), "components/fold.yaml", "primitive: details\n");
    write(
        dir.path(),
        "screens/home.yaml",
        &format!("title: Home\nbody:\n{body}"),
    );
    dir
}

const TABS: &str = "primitive: tabs\nprops:\n  tab: tab\n  tablist: bar\n";
const BODY: &str = "- component: views\n  children:\n  - component: view\n    props:\n      label: One\n  - component: view\n    props:\n      label: Two\n- component: more\n- component: fold\n  text: Why\n  props:\n    open: true\n";

fn problems(spec: &Spec) -> Vec<String> {
    validate(spec).iter().map(ToString::to_string).collect()
}

fn refused(dir: &Path) -> Vec<String> {
    match load(dir) {
        Err(Error::Invalid(found)) => found.iter().map(ToString::to_string).collect(),
        other => panic!("expected an invalid spec, got {other:?}"),
    }
}

#[test]
fn tabs_with_panels_and_the_new_props_are_valid() {
    let dir = spec_dir(TABS, BODY);
    let spec = load(dir.path()).unwrap_or_else(|e| panic!("{e}"));
    assert!(spec.breakpoints["web"].fluid);
    assert_eq!(problems(&spec), Vec::<String>::new());
}

#[test]
fn tabs_need_a_button_tab_and_a_stack_tablist() {
    let dir = spec_dir("primitive: tabs\nprops:\n  tab: bar\n", BODY);
    let found = refused(dir.path());
    assert!(
        found
            .iter()
            .any(|p| p.contains("props.tab") && p.contains("a button component")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|p| p.contains("props.tablist") && p.contains("none")),
        "{found:?}"
    );
}

#[test]
fn tabs_need_a_panel() {
    let body = "- component: views\n  children:\n  - component: more\n";
    let found = refused(spec_dir(TABS, body).path());
    assert!(
        found.iter().any(|p| p.contains("one or more panels")),
        "{found:?}"
    );
}

#[test]
fn the_new_design_props_refuse_literals() {
    let dir = spec_dir(TABS, BODY);
    write(
        dir.path(),
        "components/more.yaml",
        "primitive: stack\nprops:\n  basis: 20px\n  gradient: '{color.ink}'\n  clip: scroll\n",
    );
    let found = refused(dir.path());
    assert!(found.iter().any(|p| p.contains("props.basis")), "{found:?}");
    assert!(
        found.iter().any(|p| p.contains("props.gradient")),
        "{found:?}"
    );
    assert!(found.iter().any(|p| p.contains("props.clip")), "{found:?}");
}

#[test]
fn post_methods_are_post_put_or_delete() {
    let action = |m: &str| {
        format!("- component: tab\n  action:\n    post:\n      url: /api/x\n      method: {m}\n")
    };
    let ok = spec_dir(TABS, &action("delete"));
    assert_eq!(
        problems(&load(ok.path()).unwrap_or_else(|e| panic!("{e}"))),
        Vec::<String>::new()
    );
    let found = refused(spec_dir(TABS, &action("patch")).path());
    assert!(
        found.iter().any(|p| p.contains("post, put or delete")),
        "{found:?}"
    );
}

#[test]
fn named_slots_keep_unfilled_children_and_reject_unknown_fills() {
    let component = "primitive: stack\nprops: {container: inline-size}\nat:\n  container:max-width:480: {gap: '{space.1}'}\nchildren:\n- component: text\n  text: Title\n  props: {slot: title}\n- component: text\n  text: Body\n";
    let body = "- component: views\n  children:\n  - component: text\n    text: Changed\n    props: {fill: title}\n";
    let dir = spec_dir(component, body);
    let spec = load(dir.path()).unwrap();
    let nodes = renderwright_document_spec::bind::expand(
        &spec,
        "home",
        &spec.screens["home"].body,
        &Default::default(),
    );
    assert_eq!(nodes[0].children[0].text.as_deref(), Some("Changed"));
    assert_eq!(nodes[0].children[1].text.as_deref(), Some("Body"));
    let bad = spec_dir(component, &body.replace("fill: title", "fill: other"));
    assert!(
        refused(bad.path())
            .iter()
            .any(|e| e.contains("unique named slot"))
    );
}

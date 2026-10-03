use std::fs;
use std::path::{Path, PathBuf};

use renderwright_render::{Cell, Target, html};
use renderwright_spec::{Spec, load, read, validate};

const TABS: &[(&str, &str)] = &[
    ("tab-overview", "Overview"),
    ("tab-plan", "Plan"),
    ("tab-review", "Review"),
    ("tab-progress", "Progress"),
    ("tab-deploys", "Deploys"),
    ("tab-conversation", "Conversation"),
    ("tab-details", "Details"),
    ("tab-map", "Map"),
];

fn tabs_component(tabs: &[(&str, &str)], tab: &str) -> String {
    let mut out = "primitive: tabs\nchildren:\n".to_owned();
    for (id, text) in tabs {
        out += &format!("- id: {id}\n  component: {tab}\n  text: {text}\n");
    }
    out
}

/// A spec holding the worked example's components plus one screen per `(name, body)`.
fn spec(screens: &[(&str, &str)]) -> (tempfile::TempDir, Spec) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let research: Vec<_> = [("tab-research", "Research")]
        .into_iter()
        .chain(TABS.iter().copied().filter(|(id, _)| *id != "tab-plan"))
        .collect();
    let names: Vec<_> = screens.iter().map(|(n, _)| *n).collect();
    let files = [
        (
            "spec.yaml".to_owned(),
            format!(
                "name: sel\nbreakpoints:\n  desktop: {{width: 1280, height: 800}}\nthemes: [light]\n\
                 components: [tab, plain_tab, project_tabs, project_tabs_research, plain_tabs]\n\
                 screens: [{}]\n",
                names.join(", ")
            ),
        ),
        (
            "tokens/light.tokens.json".to_owned(),
            r##"{"color":{"$type":"color","primary_ink":{"$value":"#1c7ed6"}}}"##.to_owned(),
        ),
        (
            "components/tab.yaml".to_owned(),
            "primitive: tab\nvariants:\n  default: {}\n  active:\n    active: true\n    color: '{color.primary_ink}'\n"
                .to_owned(),
        ),
        ("components/plain_tab.yaml".to_owned(), "primitive: tab\n".to_owned()),
        ("components/project_tabs.yaml".to_owned(), tabs_component(TABS, "tab")),
        (
            "components/project_tabs_research.yaml".to_owned(),
            tabs_component(&research, "tab"),
        ),
        (
            "components/plain_tabs.yaml".to_owned(),
            tabs_component(&TABS[..2], "plain_tab"),
        ),
    ];
    let screens = screens.iter().map(|(name, body)| {
        (
            format!("screens/{name}.yaml"),
            format!("title: {name}\nbody:\n{body}"),
        )
    });
    for (path, text) in files.into_iter().chain(screens) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let spec = read(root).unwrap();
    (dir, spec)
}

fn render(spec: &Spec, screen: &str) -> String {
    let cell = Cell {
        target: Target::Screen(screen.to_owned()),
        breakpoint: "desktop".to_owned(),
        theme: "light".to_owned(),
    };
    html(spec, &cell).unwrap()
}

/// Each `role="tab"` button in the document: its text, whether it is selected and its variant.
fn tabs(doc: &str) -> Vec<(String, bool, Option<String>)> {
    doc.split("<button ")
        .skip(1)
        .filter(|b| b.contains(r#"role="tab""#))
        .map(|b| {
            let (attrs, rest) = b.split_once('>').unwrap();
            let text = rest.split('<').next().unwrap().to_owned();
            let selected = attrs.contains(r#"aria-selected="true""#);
            let variant = attrs
                .split_once(r#"data-rw-variant=""#)
                .map(|(_, v)| v.split('"').next().unwrap().to_owned());
            (text, selected, variant)
        })
        .collect()
}

fn only_selected(doc: &str, want: &[&str], selected: &str) {
    assert_eq!(doc.matches(r#"role="tablist""#).count(), 1);
    let found = tabs(doc);
    let texts: Vec<_> = found.iter().map(|(t, _, _)| t.as_str()).collect();
    assert_eq!(texts, want);
    for (text, on, variant) in found {
        let active = text == selected;
        assert_eq!(on, active, "{text} aria-selected");
        assert_eq!(
            variant.as_deref(),
            active.then_some("active"),
            "{text} variant"
        );
    }
}

#[test]
fn select_marks_the_named_child_active_and_leaves_the_others() {
    let (_dir, spec) = spec(&[
        (
            "plan",
            "- id: sections\n  component: project_tabs\n  select: tab-plan\n",
        ),
        (
            "research",
            "- component: project_tabs_research\n  select: tab-research\n",
        ),
    ]);
    assert_eq!(validate(&spec), []);
    let texts: Vec<_> = TABS.iter().map(|(_, t)| *t).collect();
    only_selected(&render(&spec, "plan"), &texts, "Plan");
    let research = [
        "Research",
        "Overview",
        "Review",
        "Progress",
        "Deploys",
        "Conversation",
        "Details",
        "Map",
    ];
    only_selected(&render(&spec, "research"), &research, "Research");
}

fn errors(body: &str) -> Vec<(String, String)> {
    let (_dir, spec) = spec(&[("home", body)]);
    validate(&spec)
        .into_iter()
        .map(|d| (d.path, d.message))
        .collect()
}

#[test]
fn select_naming_no_child_of_the_component_fails() {
    let found = errors("- component: project_tabs\n  select: tab-research\n");
    assert_eq!(found.len(), 1, "{found:?}");
    let (path, message) = &found[0];
    assert_eq!(path, "body[0].select");
    assert!(
        message.contains("tab-overview, tab-plan,") && message.contains("tab-research"),
        "{message}"
    );
}

#[test]
fn select_on_a_node_with_its_own_children_fails() {
    let found = errors(
        "- component: project_tabs\n  select: tab-plan\n  children:\n  - component: tab\n    text: Plan\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "body[0].select");
}

#[test]
fn select_of_a_child_without_an_active_variant_fails() {
    let found = errors("- component: plain_tabs\n  select: tab-plan\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "body[0].select");
    assert!(found[0].1.contains("plain_tab"), "{}", found[0].1);
}

fn jinni_design() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../jinni/design");
    dir.join("spec.yaml").exists().then_some(dir)
}

/// Every project screen of the real jinni design marks its own tab, and lists no tabs itself.
#[test]
fn jinni_project_screens_each_mark_their_own_tab() {
    let Some(dir) = jinni_design() else {
        eprintln!("skipping: no jinni/design checkout");
        return;
    };
    let spec = load(&dir).unwrap();
    assert_eq!(validate(&spec), []);
    let texts: Vec<_> = TABS.iter().map(|(_, t)| *t).collect();
    for (screen, tab) in [
        ("project", "Overview"),
        ("invoke-project-overview", "Overview"),
        ("invoke-project-plan", "Plan"),
        ("invoke-project-review", "Review"),
        ("invoke-project-progress", "Progress"),
        ("invoke-project-deploys", "Deploys"),
    ] {
        let yaml = fs::read_to_string(dir.join(format!("screens/{screen}.yaml"))).unwrap();
        assert!(!yaml.contains("component: tab\n"), "{screen} lists tabs");
        let doc = render(&spec, screen);
        let row = doc
            .split_once(r#"data-rw-component="project_tabs" data-rw-primitive"#)
            .unwrap_or_else(|| panic!("{screen} has no project_tabs"))
            .1;
        let row = row.split("</div>").next().unwrap();
        only_selected(row, &texts, tab);
    }
}

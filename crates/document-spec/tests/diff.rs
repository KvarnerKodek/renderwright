use std::fs;
use std::path::{Path, PathBuf};

use renderwright_document_spec::{Spec, diff, load, read, save};

fn minimal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal")
}

/// fixtures/application/minimal with each `(file, from, to)` replacement applied, loaded.
fn edited(edits: &[(&str, &str, &str)]) -> Spec {
    let dir = tempfile::tempdir().unwrap();
    save(&read(&minimal()).unwrap(), dir.path()).unwrap();
    for (file, from, to) in edits {
        let path = dir.path().join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "`{from}` in {file}");
        fs::write(&path, text.replace(from, to)).unwrap();
    }
    load(dir.path()).unwrap()
}

fn changes(edits: &[(&str, &str, &str)], want: &[&str]) {
    let old = load(&minimal()).unwrap();
    assert_eq!(diff(&old, &edited(edits)), want);
}

#[test]
fn an_unchanged_spec_has_no_diff() {
    changes(&[], &[]);
}

fn reverse_yaml(v: serde_yaml_ng::Value) -> serde_yaml_ng::Value {
    use serde_yaml_ng::Value;
    match v {
        Value::Mapping(m) => Value::Mapping(
            m.into_iter()
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|(k, v)| (k, reverse_yaml(v)))
                .collect(),
        ),
        Value::Sequence(s) => Value::Sequence(s.into_iter().map(reverse_yaml).collect()),
        v => v,
    }
}

fn reverse_json(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .rev()
                .map(|(k, v)| (k, reverse_json(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(reverse_json).collect()),
        v => v,
    }
}

fn files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .flat_map(|e| {
            let path = e.unwrap().path();
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

#[test]
fn reordered_keys_have_no_diff() {
    let dir = tempfile::tempdir().unwrap();
    let old = edited(&[
        (
            "tokens/dark.tokens.json",
            "\"$type\": \"color\",",
            "\"$type\": \"color\", \"$extensions\": {\"x\": 1, \"y\": {\"p\": 2, \"q\": 3}},",
        ),
        (
            "tokens/dark.tokens.json",
            "\"$description\": \"Interactive elements\"",
            "\"$description\": \"Interactive elements\", \"$extensions\": {\"a\": 1, \"b\": 2}",
        ),
    ]);
    save(&old, dir.path()).unwrap();
    for path in files(dir.path()) {
        let text = fs::read_to_string(&path).unwrap();
        let out = if path.extension().unwrap() == "json" {
            serde_json::to_string_pretty(&reverse_json(serde_json::from_str(&text).unwrap()))
                .unwrap()
        } else {
            serde_yaml_ng::to_string(&reverse_yaml(serde_yaml_ng::from_str(&text).unwrap()))
                .unwrap()
        };
        assert_ne!(out, text, "{}", path.display());
        fs::write(&path, out).unwrap();
    }
    let new = load(dir.path()).unwrap();
    let first = |s: &Spec| s.components["card"].props.keys().next().cloned();
    assert_ne!(first(&old), first(&new));
    assert_eq!(diff(&old, &new), Vec::<String>::new());
}

#[test]
fn a_variant_change_shows_with_the_props_it_resolves_to() {
    changes(
        &[(
            "screens/home.yaml",
            "variant: primary",
            "variant: secondary",
        )],
        &[
            "home/hero/button#cta.variant: primary -> secondary",
            "home/hero/button#cta.props.background: {color.accent} -> {color.bg}",
            "home/hero/button#cta.props.color: {color.bg} -> {color.ink}",
        ],
    );
}

#[test]
fn a_state_set_on_a_node() {
    changes(
        &[(
            "screens/home.yaml",
            "variant: primary",
            "variant: primary\n    state: disabled",
        )],
        &[
            "home/hero/button#cta.state: (none) -> disabled",
            "home/hero/button#cta.props.opacity: (none) -> {opacity.disabled}",
        ],
    );
}

#[test]
fn text_changes_are_quoted() {
    changes(
        &[(
            "screens/home.yaml",
            "text: Get started",
            "text: 'Get  started '",
        )],
        &[r#"home/hero/button#cta.text: "Get started" -> "Get  started ""#],
    );
}

#[test]
fn a_node_token_reference() {
    changes(
        &[(
            "screens/home.yaml",
            "href: /start",
            "href: /start\n      radius: '{radius.md}'\n      padding: '{space.4}'",
        )],
        &["home/hero/button#cta.props.padding: {space.2} -> {space.4}"],
    );
}

#[test]
fn a_component_change_shows_on_every_node_that_uses_it() {
    changes(
        &[(
            "components/card.yaml",
            "gap: '{space.4}'",
            "gap: '{space.2}'",
        )],
        &[
            "component/card.props.gap: {space.4} -> {space.2}",
            "home/card#hero.props.gap: {space.4} -> {space.2}",
        ],
    );
}

#[test]
fn component_variants_and_states() {
    changes(
        &[
            (
                "components/button.yaml",
                "states:\n  default: {}\n",
                "  ghost:\n    color: '{color.accent}'\nstates:\n",
            ),
            (
                "components/button.yaml",
                "primitive: button",
                "primitive: link",
            ),
        ],
        &[
            "component/button.primitive: button -> link",
            "component/button.variants.ghost: added",
            "component/button.states.default: removed",
        ],
    );
}

#[test]
fn token_values_and_types() {
    changes(
        &[
            ("tokens/dark.tokens.json", "\"#34e7b8\"", "\"#00ff00\""),
            (
                "tokens/light.tokens.json",
                "\"$type\": \"number\",\n      \"$value\": 0.5",
                "\"$type\": \"number\",\n      \"$value\": 0.4,\n      \"$description\": \"Faded\"",
            ),
            ("tokens/dark.tokens.json", "\"value\": 6,", "\"value\": 8,"),
        ],
        &[
            "theme/dark/color.accent: #34e7b8 -> #00ff00",
            "theme/dark/radius.md.value: 6 -> 8",
            "theme/light/opacity.disabled: 0.5 -> 0.4",
            r#"theme/light/opacity.disabled.$description: (none) -> "Faded""#,
        ],
    );
}

#[test]
fn nodes_added_and_removed() {
    changes(
        &[(
            "screens/home.yaml",
            "  - component: heading\n    text: Minimal example\n    props:\n      level: 1\n",
            "  - component: text\n    text: Intro\n",
        )],
        &["home/hero/text[0]: added", "home/hero/heading[0]: removed"],
    );
    changes(
        &[(
            "screens/home.yaml",
            "      href: /start\n",
            "      href: /start\n- id: footer\n  component: card\n  children:\n  - id: legal\n    component: text\n    text: (c)\n",
        )],
        &["home/card#footer: added"],
    );
}

#[test]
fn an_id_keeps_a_node_matched_when_it_moves() {
    changes(
        &[
            (
                "screens/home.yaml",
                "  - id: cta\n    component: button\n    variant: primary\n    text: Get started\n    props:\n      href: /start\n",
                "",
            ),
            (
                "screens/home.yaml",
                "body:\n",
                "body:\n- id: footer\n  component: card\n  children:\n  - id: cta\n    component: button\n    variant: primary\n    text: Get started\n    props:\n      href: /start\n",
            ),
        ],
        &[
            "home/card#footer: added",
            "home/footer/button#cta: moved from home/hero",
        ],
    );
}

#[test]
fn reordered_children() {
    changes(
        &[
            (
                "screens/home.yaml",
                "  - component: heading\n    text: Minimal example\n    props:\n      level: 1\n",
                "",
            ),
            (
                "screens/home.yaml",
                "      href: /start\n",
                "      href: /start\n  - component: heading\n    text: Minimal example\n    props:\n      level: 1\n",
            ),
        ],
        &["home/hero.children: heading[0], cta -> cta, heading[0]"],
    );
}

#[test]
fn manifest_changes() {
    changes(
        &[
            ("spec.yaml", "width: 390", "width: 400"),
            ("screens/home.yaml", "title: Home", "title: Start"),
        ],
        &[
            "breakpoint/mobile.width: 390 -> 400",
            r#"home.title: "Home" -> "Start""#,
        ],
    );
}

#[test]
fn screens_added_and_removed() {
    let old = load(&minimal()).unwrap();
    let mut new = old.clone();
    let home = new.screens.shift_remove("home").unwrap();
    new.screens.insert("about".into(), home);
    assert_eq!(diff(&old, &new), ["about: added", "home: removed"]);
}

#[test]
fn the_page_surface() {
    let edit = ("spec.yaml", "components:\n", "page: card\ncomponents:\n");
    changes(&[edit], &["page: (none) -> card"]);
}

#[test]
fn a_component_body_change_shows_on_the_component_and_every_screen_that_renders_it() {
    let body = |text: &str| {
        let dir = tempfile::tempdir().unwrap();
        save(&read(&minimal()).unwrap(), dir.path()).unwrap();
        let home = dir.path().join("screens/home.yaml");
        let (head, children) = fs::read_to_string(&home)
            .unwrap()
            .split_once("  children:\n")
            .map(|(h, c)| (h.to_owned(), c.to_owned()))
            .unwrap();
        fs::write(&home, head).unwrap();
        let card = dir.path().join("components/card.yaml");
        let body = children
            .lines()
            .map(|l| &l[2..])
            .collect::<Vec<_>>()
            .join("\n");
        let card_text = fs::read_to_string(&card).unwrap();
        fs::write(
            &card,
            format!("{card_text}children:\n{body}\n").replace("Get started", text),
        )
        .unwrap();
        load(dir.path()).unwrap()
    };
    assert_eq!(
        diff(&body("Get started"), &body("Start now")),
        [
            "home/hero/button#cta.text: \"Get started\" -> \"Start now\"",
            "component/card/button#cta.text: \"Get started\" -> \"Start now\"",
        ]
    );
}

use std::fs;
use std::path::{Path, PathBuf};

use renderwright_spec::{Node, Props, Scalar, Spec, diff, load, read, save, validate};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/application")
        .join(name)
}

fn button(spec: &Spec, variant: &str, state: &str) -> Vec<(String, String)> {
    let node = Node {
        id: None,
        component: "button".into(),
        variant: Some(variant.into()),
        state: Some(state.into()),
        text: None,
        select: None,
        props: Props::new(),
        at: Default::default(),
        children: Vec::new(),
    };
    spec.props(&node)
        .into_iter()
        .map(|(k, v)| match v {
            Scalar::Str(s) => (k, s),
            v => panic!("{k}: {v:?}"),
        })
        .collect()
}

fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
    want.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

const BASE: &[(&str, &str)] = &[
    ("padding", "{space.3}"),
    ("radius", "{radius.full}"),
    ("typography", "{type.label}"),
    ("case", "uppercase"),
];

fn with_base(rest: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs(&[BASE, rest].concat())
}

#[test]
fn a_variant_state_layers_after_the_shared_state() {
    let spec = load(&example("layout")).unwrap();
    assert_eq!(
        button(&spec, "secondary", "hover"),
        with_base(&[
            ("background", "{color.clear}"),
            ("color", "{color.accent}"),
            ("border", "{border.accent}"),
        ])
    );
    assert_eq!(
        button(&spec, "primary", "hover"),
        with_base(&[
            ("background", "{color.accent}"),
            ("color", "{color.on-accent}"),
            ("border", "{border.accent}"),
            ("opacity", "{opacity.hover}"),
        ])
    );
    assert_eq!(
        button(&spec, "ghost", "hover"),
        with_base(&[
            ("background", "{color.clear}"),
            ("color", "{color.ink}"),
            ("border", "{border.none}"),
        ])
    );
    assert_eq!(
        button(&spec, "secondary", "default"),
        with_base(&[
            ("background", "{color.clear}"),
            ("color", "{color.ink-dim}"),
            ("border", "{border.line}"),
        ])
    );
}

/// fixtures/application/layout with `from` replaced by `to` in its button, read without validating.
fn edited(from: &str, to: &str) -> Spec {
    let dir = tempfile::tempdir().unwrap();
    save(&read(&example("layout")).unwrap(), dir.path()).unwrap();
    let path = dir.path().join("components/button.yaml");
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches(from).count(), 1, "`{from}` in button.yaml");
    fs::write(&path, text.replace(from, to)).unwrap();
    read(dir.path()).unwrap()
}

fn errors(spec: &Spec) -> Vec<String> {
    validate(spec).iter().map(ToString::to_string).collect()
}

#[test]
fn variant_state_names_and_values_are_validated() {
    assert_eq!(
        errors(&edited(
            "variant_states:\n  primary:",
            "variant_states:\n  outline:"
        )),
        [
            "components/button.yaml:variant_states.outline: expected a variant of `button`: \
          `primary`, `secondary`, `ghost`, found `outline`"
        ]
    );
    assert_eq!(
        errors(&edited(
            "  secondary:\n    hover:",
            "  secondary:\n    pressed:"
        )),
        [
            "components/button.yaml:variant_states.secondary.pressed: expected a state of `button`: \
          `default`, `hover`, `focus`, `disabled`, found `pressed`"
        ]
    );
    assert_eq!(
        errors(&edited(
            "      color: '{color.accent}'",
            "      color: '#34e7b8'"
        )),
        [
            "components/button.yaml:variant_states.secondary.hover.color: expected a {token} \
          reference to a color token, found literal `#34e7b8`"
        ]
    );
}

#[test]
fn variant_states_round_trip_and_diff() {
    for name in ["minimal", "layout"] {
        let dir = tempfile::tempdir().unwrap();
        save(&load(&example(name)).unwrap(), dir.path()).unwrap();
        let before = example(name).join("components/button.yaml");
        assert_eq!(
            fs::read(dir.path().join("components/button.yaml")).unwrap(),
            fs::read(&before).unwrap(),
            "{name}"
        );
    }
    let minimal = fs::read_to_string(example("minimal").join("components/button.yaml")).unwrap();
    assert!(!minimal.contains("variant_states"));

    let old = load(&example("layout")).unwrap();
    let new = edited(
        "      color: '{color.accent}'",
        "      color: '{color.ink}'",
    );
    assert_eq!(
        diff(&old, &new),
        [
            "component/button.variant_states.secondary.hover.props.color: {color.accent} -> {color.ink}"
        ]
    );
}

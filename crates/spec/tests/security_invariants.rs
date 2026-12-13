use std::fs;
use std::path::Path;

use renderwright_spec::{
    Breakpoint, Component, Node, Props, Scalar, Screen, Spec, TokenGroup, diff, load, save,
    validate,
};

#[test]
fn typed_alias_cycle_is_rejected_by_validate() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("spec.yaml"),
        "name: cyc\nbreakpoints:\n  d: {width: 800, height: 600}\nthemes: [light]\ncomponents: []\nscreens: []\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("tokens")).unwrap();
    fs::write(
        dir.path().join("tokens/light.tokens.json"),
        r#"{"a": {"$type": "color", "$value": "{a}"}}"#,
    )
    .unwrap();
    let err = load(dir.path()).unwrap_err();
    assert!(err.to_string().contains("cycle"), "{err}");
}

#[test]
fn dotted_token_key_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("spec.yaml"),
        "name: dot\nbreakpoints:\n  d: {width: 800, height: 600}\nthemes: [light]\ncomponents: []\nscreens: []\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("tokens")).unwrap();
    fs::write(
        dir.path().join("tokens/light.tokens.json"),
        r##"{"a.b": {"$type": "color", "$value": "#ffffff"}}"##,
    )
    .unwrap();
    assert!(load(dir.path()).is_err());
}

#[test]
fn unknown_prop_with_token_ref_rejected_and_placeholder_literal_allowed() {
    let mut spec =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal"))
            .unwrap();
    spec.components
        .get_mut("button")
        .unwrap()
        .props
        .insert("colro".into(), Scalar::Str("{color.bg}".into()));
    let diags = validate(&spec);
    assert!(diags.iter().any(|d| d.path.contains("colro")), "{diags:?}");

    let mut ok_spec =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal"))
            .unwrap();
    ok_spec.screens.get_mut("home").unwrap().body.push(Node {
        id: None,
        component: "input".into(),
        variant: None,
        state: None,
        text: None,
        select: None,
        props: Props::from([("placeholder".into(), Scalar::Str("{email}".into()))]),
        at: Default::default(),
        children: vec![],
    });
    assert!(validate(&ok_spec).is_empty());
}

#[test]
fn zero_breakpoint_and_huge_gradient_position_are_rejected() {
    let mut spec =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal"))
            .unwrap();
    spec.breakpoints.insert(
        "bad".into(),
        Breakpoint {
            width: 0,
            height: 0,
        },
    );
    let diags = validate(&spec);
    assert!(diags.iter().any(|d| d.path == "breakpoints.bad.width"));
    assert!(diags.iter().any(|d| d.path == "breakpoints.bad.height"));

    let bad_scalar: Result<Scalar, _> = serde_yaml_ng::from_str(".nan");
    assert!(bad_scalar.is_err());
}

#[test]
fn component_dag_bomb_terminates_fast() {
    let mut spec = Spec {
        name: "dag".into(),
        breakpoints: [(
            "d".into(),
            Breakpoint {
                width: 800,
                height: 600,
            },
        )]
        .into(),
        base: None,
        themes: [("light".into(), TokenGroup::default())].into(),
        page: None,
        components: Default::default(),
        screens: Default::default(),
    };
    for i in 0..24 {
        let next = format!("c{}", i + 1);
        let children = if i < 23 {
            vec![
                Node {
                    id: None,
                    component: next.clone(),
                    variant: None,
                    state: None,
                    text: None,
                    select: None,
                    props: Props::new(),
                    at: Default::default(),
                    children: vec![],
                },
                Node {
                    id: None,
                    component: next,
                    variant: None,
                    state: None,
                    text: None,
                    select: None,
                    props: Props::new(),
                    at: Default::default(),
                    children: vec![],
                },
            ]
        } else {
            vec![]
        };
        spec.components.insert(
            format!("c{i}"),
            Component {
                primitive: "stack".into(),
                props: Props::new(),
                variants: Default::default(),
                states: Default::default(),
                variant_states: Default::default(),
                at: Default::default(),
                children,
                mantine: None,
            },
        );
    }
    spec.screens.insert(
        "s".into(),
        Screen {
            title: "s".into(),
            body: vec![Node {
                id: None,
                component: "c0".into(),
                variant: None,
                state: None,
                text: None,
                select: None,
                props: Props::new(),
                at: Default::default(),
                children: vec![],
            }],
        },
    );
    let diags = validate(&spec);
    assert!(!diags.is_empty());
}

#[test]
fn diff_detects_removal_in_second_component_instance() {
    let mut old = Spec {
        name: "inst".into(),
        breakpoints: [(
            "d".into(),
            Breakpoint {
                width: 800,
                height: 600,
            },
        )]
        .into(),
        base: None,
        themes: [("light".into(), TokenGroup::default())].into(),
        page: None,
        components: [(
            "box".into(),
            Component {
                primitive: "stack".into(),
                props: Props::new(),
                variants: Default::default(),
                states: Default::default(),
                variant_states: Default::default(),
                at: Default::default(),
                children: vec![Node {
                    id: None,
                    component: "text".into(),
                    variant: None,
                    state: None,
                    text: Some("hi".into()),
                    select: None,
                    props: Props::new(),
                    at: Default::default(),
                    children: vec![],
                }],
                mantine: None,
            },
        )]
        .into(),
        screens: [(
            "home".into(),
            Screen {
                title: "Home".into(),
                body: vec![
                    Node {
                        id: Some("a".into()),
                        component: "box".into(),
                        variant: None,
                        state: None,
                        text: None,
                        select: None,
                        props: Props::new(),
                        at: Default::default(),
                        children: vec![],
                    },
                    Node {
                        id: Some("b".into()),
                        component: "box".into(),
                        variant: None,
                        state: None,
                        text: None,
                        select: None,
                        props: Props::new(),
                        at: Default::default(),
                        children: vec![],
                    },
                ],
            },
        )]
        .into(),
    };
    let mut new = old.clone();
    new.screens.get_mut("home").unwrap().body[1].children = vec![Node {
        id: None,
        component: "button".into(),
        variant: None,
        state: None,
        text: Some("go".into()),
        select: None,
        props: Props::new(),
        at: Default::default(),
        children: vec![],
    }];
    let changes = diff(&old, &new);
    assert!(
        changes.iter().any(|c| c == "home/b/text[0]: removed"),
        "{changes:?}"
    );
    let _ = &mut old;
}

#[cfg(unix)]
#[test]
fn save_refuses_symlinked_subdirectory() {
    let dir = tempfile::tempdir().unwrap();
    let victim = tempfile::tempdir().unwrap();
    fs::write(victim.path().join("keep.yaml"), "important").unwrap();
    std::os::unix::fs::symlink(victim.path(), dir.path().join("components")).unwrap();
    let spec =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal"))
            .unwrap();
    assert!(save(&spec, dir.path()).is_err());
    assert!(victim.path().join("keep.yaml").exists());
}

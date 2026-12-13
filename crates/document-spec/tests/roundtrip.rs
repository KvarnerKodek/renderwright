use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use proptest::prelude::*;
use renderwright_document_spec::{
    Breakpoint, Component, Deprecated, Node, Props, Scalar, Screen, Spec, Token, TokenGroup,
    TokenNode, TokenType, load, read, save, validate,
};
use serde_json::Value;

fn examples() -> Vec<PathBuf> {
    unsafe {
        std::env::set_var(
            "RENDERWRIGHT_DESIGN_SYSTEMS",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/design-systems"),
        )
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/documents");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join(renderwright_document_spec::MANIFEST).is_file())
        .collect();
    dirs.sort();
    assert!(
        !dirs.is_empty(),
        "no example specs under {}",
        root.display()
    );
    dirs
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn saving_an_example_preserves_canonical_bytes_after_formatting() {
    for dir in examples() {
        let spec = load(&dir).unwrap_or_else(|e| panic!("{e}"));
        let out = tempfile::tempdir().unwrap();
        save(&spec, out.path()).unwrap();
        // JSON-authored specs use the YAML extension. The formatter converts
        // them to YAML on the first save, which must then be byte-stable.
        let manifest = fs::read_to_string(dir.join(renderwright_document_spec::MANIFEST)).unwrap();
        let before = if manifest.trim_start().starts_with('{') {
            let normalized = load(out.path()).unwrap();
            assert_eq!(spec, normalized);
            let canonical = tempfile::tempdir().unwrap();
            save(&normalized, canonical.path()).unwrap();
            files(canonical.path())
        } else {
            files(&dir)
        };
        let after = files(out.path());
        assert_eq!(
            before.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>(),
            "{}",
            dir.display()
        );
        for (path, bytes) in &before {
            assert_eq!(
                String::from_utf8_lossy(bytes),
                String::from_utf8_lossy(&after[path]),
                "{} changed on save",
                dir.join(path).display()
            );
        }
    }
}

#[test]
fn loading_a_saved_example_is_equal() {
    for dir in examples() {
        let spec = load(&dir).unwrap();
        let out = tempfile::tempdir().unwrap();
        save(&spec, out.path()).unwrap();
        assert_eq!(load(out.path()).unwrap(), spec, "{}", dir.display());
    }
}

#[test]
fn load_rejects_an_unsafe_name() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("spec.yaml"),
        "name: x\nbreakpoints: {}\nthemes: []\ncomponents:\n- ../escape\nscreens: []\n",
    )
    .unwrap();
    let err = load(dir.path()).unwrap_err().to_string();
    assert!(
        err.contains("spec.yaml") && err.contains("../escape"),
        "{err}"
    );
}

#[test]
fn saving_over_a_spec_removes_what_it_no_longer_lists() {
    let dir = &examples()[0];
    let mut spec = load(dir).unwrap();
    let out = tempfile::tempdir().unwrap();
    save(&spec, out.path()).unwrap();
    let removed = spec
        .components
        .keys()
        .find(|k| !spec.origin.components.contains(k))
        .unwrap()
        .clone();
    spec.components.shift_remove(&removed);
    save(&spec, out.path()).unwrap();
    let fresh = tempfile::tempdir().unwrap();
    save(&spec, fresh.path()).unwrap();
    assert!(
        !out.path()
            .join(renderwright_document_spec::component_path(&removed))
            .exists()
    );
    assert_eq!(files(out.path()), files(fresh.path()));
}

fn name() -> impl Strategy<Value = String> {
    "[a-z0-9][a-z0-9_-]{0,8}"
}

fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        prop::sample::select(vec![
            "",
            "true",
            "null",
            "~",
            "3",
            "-1.5",
            "1e3",
            "0x1f",
            "yes",
            "no",
            "on",
            "- x",
            "#x",
            "{color.bg}",
            " lead",
            "trail ",
            "a\nb",
            "a\n",
            "'q'",
            "\"q\"",
            "a: b",
            "*ref",
            "&anchor",
            "!tag",
            "%",
        ])
        .prop_map(String::from),
    ]
}

fn float() -> impl Strategy<Value = f64> {
    any::<f64>().prop_filter("finite", |f| f.is_finite())
}

fn scalar() -> impl Strategy<Value = Scalar> {
    prop_oneof![
        any::<bool>().prop_map(Scalar::Bool),
        any::<i64>().prop_map(Scalar::Int),
        float().prop_map(Scalar::Float),
        text().prop_map(Scalar::Str),
    ]
}

fn props() -> impl Strategy<Value = Props> {
    prop::collection::vec((name(), scalar()), 0..4).prop_map(IndexMap::from_iter)
}

fn json() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        float().prop_map(Value::from),
        text().prop_map(Value::from),
    ];
    leaf.prop_recursive(3, 16, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::vec((text(), inner), 0..4)
                .prop_map(|kv| Value::Object(kv.into_iter().collect())),
        ]
    })
}

fn token_type() -> impl Strategy<Value = Option<TokenType>> {
    prop::option::of(prop::sample::select(vec![
        TokenType::Color,
        TokenType::Dimension,
        TokenType::FontFamily,
        TokenType::FontWeight,
        TokenType::Duration,
        TokenType::CubicBezier,
        TokenType::Number,
        TokenType::StrokeStyle,
        TokenType::Border,
        TokenType::Transition,
        TokenType::Shadow,
        TokenType::Gradient,
        TokenType::Typography,
    ]))
}

fn deprecated() -> impl Strategy<Value = Option<Deprecated>> {
    prop::option::of(prop_oneof![
        any::<bool>().prop_map(Deprecated::Flag),
        text().prop_map(Deprecated::Reason)
    ])
}

fn token_group() -> impl Strategy<Value = TokenGroup> {
    let token = (
        token_type(),
        json(),
        prop::option::of(text()),
        deprecated(),
        prop::option::of(json()),
    )
        .prop_map(|(kind, value, description, deprecated, extensions)| {
            TokenNode::Token(Token {
                kind,
                value,
                description,
                deprecated,
                extensions,
            })
        });
    let node = token.prop_recursive(3, 24, 4, |inner| group_of(inner).prop_map(TokenNode::Group));
    group_of(node)
}

fn group_of(child: impl Strategy<Value = TokenNode>) -> impl Strategy<Value = TokenGroup> {
    (
        token_type(),
        prop::option::of(text()),
        deprecated(),
        prop::option::of(json()),
        prop::collection::vec((name(), child), 0..4),
    )
        .prop_map(
            |(kind, description, deprecated, extensions, children)| TokenGroup {
                kind,
                description,
                deprecated,
                extensions,
                children: IndexMap::from_iter(children),
            },
        )
}

fn node_fields() -> impl Strategy<Value = NodeFields> {
    (
        prop::option::of(name()),
        name(),
        prop::option::of(name()),
        prop::option::of(name()),
        prop::option::of(text()),
        props(),
    )
}

fn node() -> impl Strategy<Value = Node> {
    let leaf = node_fields().prop_map(|f| to_node(f, vec![]));
    leaf.prop_recursive(3, 16, 3, |inner| {
        (node_fields(), prop::collection::vec(inner, 0..3))
            .prop_map(|(f, children)| to_node(f, children))
    })
}

type NodeFields = (
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Props,
);

fn to_node((id, component, variant, state, text, props): NodeFields, children: Vec<Node>) -> Node {
    Node {
        id,
        component,
        variant,
        state,
        text,
        props,
        children,
        ..Node::default()
    }
}

fn spec() -> impl Strategy<Value = Spec> {
    let component = (
        name(),
        props(),
        prop::collection::vec((name(), props()), 0..3),
        prop::collection::vec((name(), props()), 0..3),
        prop::collection::vec(props(), 0..3),
        prop::collection::vec(node(), 0..2),
    )
        .prop_map(|(primitive, props, variants, states, layers, children)| {
            let variant_states = variants
                .iter()
                .zip(&states)
                .zip(layers)
                .map(|(((v, _), (s, _)), p)| (v.clone(), IndexMap::from([(s.clone(), p)])))
                .collect();
            Component {
                primitive,
                props,
                variants: IndexMap::from_iter(variants),
                states: IndexMap::from_iter(states),
                variant_states,
                at: IndexMap::new(),
                children,
            }
        });
    let screen = (text(), prop::collection::vec(node(), 0..3)).prop_map(|(title, body)| Screen {
        title,
        params: Vec::new(),
        data: IndexMap::new(),
        pages: 1,
        body,
    });
    (
        text(),
        prop::collection::vec(
            (
                name(),
                any::<u32>(),
                any::<u32>(),
                any::<bool>(),
                any::<bool>(),
            ),
            0..3,
        ),
        prop::collection::vec((name(), token_group()), 0..3),
        prop::collection::vec((name(), component), 0..3),
        prop::collection::vec((name(), screen), 0..3),
        prop::option::of(name()),
    )
        .prop_map(
            |(name, breakpoints, themes, components, screens, page)| Spec {
                name,
                extends: Vec::new(),
                overrides: Default::default(),
                breakpoints: breakpoints
                    .into_iter()
                    .map(|(n, width, height, paper, fluid)| {
                        (
                            n,
                            Breakpoint {
                                width,
                                height,
                                paper,
                                fluid,
                            },
                        )
                    })
                    .collect(),
                themes: IndexMap::from_iter(themes),
                page,
                components: IndexMap::from_iter(components),
                screens: IndexMap::from_iter(screens),
                assets: IndexMap::new(),
                fixtures: IndexMap::new(),
                strings: IndexMap::new(),
                locale: None,
                origin: Default::default(),
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn generated_specs_round_trip(spec in spec()) {
        let first = tempfile::tempdir().unwrap();
        save(&spec, first.path()).unwrap();
        let loaded = read(first.path()).unwrap();
        prop_assert_eq!(&loaded, &spec);
        prop_assert_eq!(load(first.path()).is_ok(), validate(&spec).is_empty());
        let second = tempfile::tempdir().unwrap();
        save(&loaded, second.path()).unwrap();
        prop_assert_eq!(files(first.path()), files(second.path()));
    }
}

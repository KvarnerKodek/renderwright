use std::fs;
use std::path::Path;

use renderwright_spec::{Error, read, save, stamp};
use serde_json::json;

const SPEC: &str = "name: fixture
breakpoints:
  phone: {width: 390, height: 844}
base: base
themes: [light, dark]
components: [button]
screens: [home]
";
const BASE: &str = r##"{"color":{"$type":"color","brand":{"6":{"$value":"#228be6"}},"surface":{"$value":"#ffffff"}},"radius":{"$type":"dimension","md":{"$value":"8px"}}}
"##;
const DARK: &str = r##"{"color":{"surface":{"$value":"#1a1b1e"}}}
"##;

fn example() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (file, text) in [
        ("spec.yaml", SPEC),
        ("tokens/base.tokens.json", BASE),
        ("tokens/light.tokens.json", "{}\n"),
        ("tokens/dark.tokens.json", DARK),
        ("components/button.yaml", "primitive: button\n"),
        (
            "screens/home.yaml",
            "title: Home\nbody:\n- component: button\n",
        ),
        ("README.md", "not an input\n"),
        ("expected/theme.generated.ts", "// not an input\n"),
        ("notes.txt", "not an input\n"),
    ] {
        let path = dir.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn resolved(dir: &Path, theme: &str) -> Vec<(String, String, serde_json::Value)> {
    let spec = read(dir).unwrap();
    spec.theme(theme)
        .unwrap()
        .resolved()
        .into_iter()
        .map(|t| (t.path, t.kind.to_string(), t.value))
        .collect()
}

fn diagnostics(dir: &Path) -> Vec<(String, String)> {
    match read(dir) {
        Err(Error::Invalid(d)) => d
            .into_iter()
            .map(|d| (d.file.display().to_string(), d.path))
            .collect(),
        other => panic!("expected diagnostics, got {other:?}"),
    }
}

#[test]
fn each_theme_is_the_base_overlaid_by_its_own_tokens() {
    let dir = example();
    let row = |path: &str, kind: &str, value| (path.to_owned(), kind.to_owned(), json!(value));
    assert_eq!(
        resolved(dir.path(), "light"),
        [
            row("color.brand.6", "color", "#228be6"),
            row("color.surface", "color", "#ffffff"),
            row("radius.md", "dimension", "8px"),
        ]
    );
    assert_eq!(
        resolved(dir.path(), "dark"),
        [
            row("color.brand.6", "color", "#228be6"),
            row("color.surface", "color", "#1a1b1e"),
            row("radius.md", "dimension", "8px"),
        ]
    );
    let spec = read(dir.path()).unwrap();
    assert_eq!(spec.themes.keys().collect::<Vec<_>>(), ["light", "dark"]);
}

#[test]
fn the_stamp_covers_exactly_the_files_the_manifest_names() {
    let dir = example();
    assert_eq!(
        stamp(dir.path()).unwrap(),
        "50d275e7da0400c80a6acd3e43198b5e286341c98fd2a25be7117cdd895d0f5d"
    );
    fs::write(
        dir.path().join("tokens/dark.tokens.json"),
        DARK.replace("#1a1b1e", "#1a1b1f"),
    )
    .unwrap();
    assert_eq!(
        stamp(dir.path()).unwrap(),
        "367372b55f66cd1840e7143543168b0f30bd2137692ba6bb8c5bc7fad6012b19"
    );
}

#[test]
fn a_group_where_the_base_has_a_token_is_refused() {
    let dir = example();
    fs::write(
        dir.path().join("tokens/dark.tokens.json"),
        r#"{"radius":{"md":{"sm":{"$value":"4px"}}}}"#,
    )
    .unwrap();
    assert_eq!(
        diagnostics(dir.path()),
        [("tokens/dark.tokens.json".to_owned(), "radius.md".to_owned())]
    );
}

#[test]
fn the_base_is_not_also_a_theme() {
    let dir = example();
    fs::write(
        dir.path().join("spec.yaml"),
        SPEC.replace("base: base", "base: light"),
    )
    .unwrap();
    assert_eq!(
        diagnostics(dir.path()),
        [("spec.yaml".to_owned(), "base".to_owned())]
    );
}

#[test]
fn save_writes_the_layers_unmerged() {
    let dir = example();
    let spec = read(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    fs::create_dir_all(out.path().join("tokens")).unwrap();
    fs::write(out.path().join("tokens/base.tokens.json"), "{}").unwrap();
    save(&spec, out.path()).unwrap();
    let tokens = |dir: &Path, name: &str| -> serde_json::Value {
        let text = fs::read_to_string(dir.join(format!("tokens/{name}.tokens.json"))).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    for name in ["base", "light", "dark"] {
        assert_eq!(tokens(out.path(), name), tokens(dir.path(), name), "{name}");
    }
    assert_eq!(read(out.path()).unwrap(), spec);
}

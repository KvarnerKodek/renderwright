use std::path::{Path, PathBuf};

use renderwright_document_spec::{bundle, lint, load, read_base, save, validate};

fn systems() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/design-systems");
    unsafe { std::env::set_var("RENDERWRIGHT_DESIGN_SYSTEMS", &dir) };
    dir
}

fn child(extra: &str) -> tempfile::TempDir {
    let extra = if extra.lines().any(|l| l.starts_with("components:")) {
        extra.to_owned()
    } else {
        format!("components: []\n{extra}")
    };
    systems();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("spec.yaml"),
        format!("name: child\nextends: [base]\nthemes: []\nscreens: []\n{extra}"),
    )
    .unwrap();
    dir
}

#[test]
fn a_child_sees_the_base_components_screens_and_themes() {
    let dir = child("");
    let spec = load(dir.path()).unwrap();
    assert!(spec.components.contains_key("tile"));
    assert!(spec.screens.contains_key("gallery"));
    assert!(spec.themes.contains_key("dark"));
    assert!(validate(&spec).is_empty(), "{:?}", validate(&spec));
}

#[test]
fn redefining_a_base_component_needs_an_override() {
    let dir = child("components: [tile]\n");
    std::fs::create_dir_all(dir.path().join("components")).unwrap();
    std::fs::write(
        dir.path().join("components/tile.yaml"),
        "primitive: stack\nprops: {}\n",
    )
    .unwrap();
    let err = load(dir.path())
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("tile"), "{err}");
}

#[test]
fn an_override_must_name_something_a_base_defines() {
    let dir = child("overrides:\n  components: [nope]\n");
    let err = load(dir.path())
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("nope"), "{err}");
}

#[test]
fn an_override_replaces_the_whole_component() {
    let dir = child("components: [tile]\noverrides:\n  components: [tile]\n");
    std::fs::create_dir_all(dir.path().join("components")).unwrap();
    std::fs::write(
        dir.path().join("components/tile.yaml"),
        "primitive: stack\nprops:\n  gap: '{space.1}'\n",
    )
    .unwrap();
    let spec = load(dir.path()).unwrap();
    assert_eq!(spec.components["tile"].props.len(), 1);
}

#[test]
fn saving_a_child_writes_only_its_own_files() {
    let dir = child("");
    let spec = load(dir.path()).unwrap();
    let out = tempfile::tempdir().unwrap();
    std::fs::copy(dir.path().join("spec.yaml"), out.path().join("spec.yaml")).unwrap();
    save(&spec, out.path()).unwrap();
    assert!(!out.path().join("components/tile.yaml").exists());
    assert!(!out.path().join("screens/gallery.yaml").exists());
}

#[test]
fn a_cycle_is_reported() {
    systems();
    let a = tempfile::tempdir().unwrap();
    std::fs::write(
        a.path().join("spec.yaml"),
        format!(
            "name: a\nextends: [{}]\nthemes: []\ncomponents: []\nscreens: []\n",
            a.path().display()
        ),
    )
    .unwrap();
    assert!(load(a.path()).is_err());
}

#[test]
fn the_bundle_resolves_tokens_and_carries_fixtures_and_assets() {
    let dir = child("");
    let spec = load(dir.path()).unwrap();
    let out = bundle(&spec);
    assert_eq!(out["renderwright"], 1);
    assert_eq!(out["themes"]["light"]["color.ink"]["type"], "color");
    assert!(out["themes"]["light"]["color.ink"]["value"].is_string());
    assert!(out["fixtures"].as_object().unwrap().len() >= 3);
    assert!(out["assets"]["assets/placeholder.svg"]["base64"].is_string());
    assert!(out["screens"]["gallery"]["data"].is_object());
}

#[test]
fn the_base_lints_clean_and_a_repeated_override_is_flagged() {
    let dir = child("components: [tile]\noverrides:\n  components: [tile]\n");
    let base = read_base(&systems().join("base")).ok().flatten();
    let tile = std::fs::read_to_string(systems().join("base/components/tile.yaml")).unwrap();
    std::fs::create_dir_all(dir.path().join("components")).unwrap();
    std::fs::write(dir.path().join("components/tile.yaml"), tile).unwrap();
    let spec = load(dir.path()).unwrap();
    let base = read_base(dir.path()).unwrap().or(base);
    let issues = lint(&spec, base.as_ref());
    assert!(issues.iter().any(|i| i.contains("tile")), "{issues:?}");
    let own = load(&systems().join("base")).unwrap();
    assert!(lint(&own, None).is_empty());
}

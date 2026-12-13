use std::fs;
use std::path::Path;

use renderwright_codegen::mantine;

#[test]
fn malicious_spec_name_is_rejected_before_css_generation() {
    let dir = tempfile::tempdir().unwrap();
    let src =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/mantine-contract");
    for entry in walk(&src) {
        let rel = entry.strip_prefix(&src).unwrap();
        let dest = dir.path().join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::copy(&entry, &dest).unwrap();
    }
    let manifest_path = dir.path().join("spec.yaml");
    let text = fs::read_to_string(&manifest_path).unwrap();
    fs::write(
        &manifest_path,
        text.replacen("name: sample", "name: \"x:0;} body{display:none} .y\"", 1),
    )
    .unwrap();
    let err = mantine(dir.path(), true).unwrap_err();
    assert!(err.to_string().contains("spec name"), "{err}");
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

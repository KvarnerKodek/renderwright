use std::fs;
use std::path::Path;

use renderwright_render::check;
use renderwright_spec::{read, save};

fn manifest(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_outside_spec_directory_reports_no_issues() {
    let dir = tempfile::tempdir().unwrap();
    save(&read(&manifest("../../examples/minimal")).unwrap(), dir.path()).unwrap();

    let found = check(dir.path()).await.unwrap_or_else(|e| panic!("{e}"));

    let summary: Vec<String> = found
        .iter()
        .map(|c| format!("{}: {:?}", c.cell, c.issues))
        .collect();
    assert!(summary.is_empty(), "{}", summary.join("\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_known_overflowing_spec_reports_at_least_one_issue() {
    let dir = tempfile::tempdir().unwrap();
    save(&read(&manifest("../../examples/minimal")).unwrap(), dir.path()).unwrap();
    let path = dir.path().join("screens/home.yaml");
    let mut text = fs::read_to_string(&path).unwrap();
    for (from, to) in [
        ("level: 1", "level: 1\n      typography: '{type.display}'"),
        ("text: Minimal example", "text: Antidisestablishmentarianism"),
    ] {
        assert_eq!(text.matches(from).count(), 1, "`{from}` in screens/home.yaml");
        text = text.replacen(from, to, 1);
    }
    fs::write(&path, text).unwrap();

    let found = check(dir.path()).await.unwrap_or_else(|e| panic!("{e}"));

    assert!(
        !found.is_empty() && found.iter().any(|c| !c.issues.is_empty()),
        "a heading too wide for its mobile card should surface as a reported issue"
    );
}

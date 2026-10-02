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

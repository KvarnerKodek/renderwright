use std::path::Path;

use renderwright_spec::load;

use crate::browser::{Browser, BrowserError};
use crate::matrix::{Cell, matrix};

#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    #[error(transparent)]
    Spec(#[from] renderwright_spec::Error),
    #[error(transparent)]
    Browser(#[from] BrowserError),
    #[error("failed to locate chromium: {0}")]
    Chromium(#[from] std::io::Error),
}

pub struct CellIssues {
    pub cell: Cell,
    pub issues: Vec<String>,
}

fn chromium_path() -> std::io::Result<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/chromium.sh");
    let output = std::process::Command::new(script).output()?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub async fn check(spec_dir: &Path) -> Result<Vec<CellIssues>, CheckError> {
    let spec = load(spec_dir)?;
    let chrome = chromium_path()?;
    let browser = Browser::launch(chrome).await?;
    let mut found = Vec::new();
    for cell in matrix(&spec) {
        let tree = browser.export(&spec, &cell, None).await?.tree;
        let issues: Vec<String> = tree
            .issues()
            .into_iter()
            .map(|(node, issue)| format!("{}: {issue}", node.label()))
            .collect();
        if !issues.is_empty() {
            found.push(CellIssues { cell, issues });
        }
    }
    browser.close().await;
    Ok(found)
}

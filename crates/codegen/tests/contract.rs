use std::fs;
use std::path::Path;

use renderwright_codegen::{THEME_FILE, TOKENS_FILE, mantine};

#[test]
fn the_contract_fixture_regenerates_byte_for_byte() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/mantine-contract");
    let generated = mantine(&dir, true).unwrap_or_else(|e| panic!("{e}"));
    for (file, text) in [
        (THEME_FILE, &generated.theme),
        (TOKENS_FILE, &generated.tokens),
    ] {
        let golden = fs::read_to_string(dir.join("expected").join(file)).unwrap();
        assert!(text == &golden, "{file} differs from the golden:\n{text}");
    }
}

#[test]
fn without_components_the_fixture_keeps_its_theme_and_variables_and_drops_its_rules() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/mantine-contract");
    let generated = mantine(&dir, false).unwrap_or_else(|e| panic!("{e}"));
    let expected = dir.join("expected");
    let theme = fs::read_to_string(expected.join(THEME_FILE)).unwrap();
    assert!(
        generated.theme == theme,
        "{THEME_FILE} differs from the golden"
    );
    let tokens = fs::read_to_string(expected.join(TOKENS_FILE)).unwrap();
    let rules = tokens
        .find("\n.sample-")
        .expect("the golden has component rules");
    assert_eq!(generated.tokens, tokens[..rules]);
}

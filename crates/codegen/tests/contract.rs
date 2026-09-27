use std::fs;
use std::path::Path;

use renderwright_codegen::{THEME_FILE, TOKENS_FILE, mantine};

#[test]
fn the_contract_fixture_regenerates_byte_for_byte() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantine-contract");
    let generated = mantine(&dir).unwrap_or_else(|e| panic!("{e}"));
    for (file, text) in [
        (THEME_FILE, &generated.theme),
        (TOKENS_FILE, &generated.tokens),
    ] {
        let golden = fs::read_to_string(dir.join("expected").join(file)).unwrap();
        assert!(text == &golden, "{file} differs from the golden:\n{text}");
    }
}

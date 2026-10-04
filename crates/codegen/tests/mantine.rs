use std::fs;
use std::path::{Path, PathBuf};

use renderwright_codegen::{Error, Generated, mantine};
use renderwright_spec::{inputs, read_manifest, stamp};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantine-contract")
}

/// A copy of the fixture's spec files with `edit` applied to one of them.
fn edited(file: &str, edit: impl Fn(String) -> String) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for input in inputs(&read_manifest(&fixture()).unwrap()) {
        let text = fs::read_to_string(fixture().join(&input)).unwrap();
        let text = if input == Path::new(file) {
            edit(text)
        } else {
            text
        };
        let path = dir.path().join(&input);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

/// A copy of the fixture with a `progress` component added, naming the Mantine `Progress`
/// component, and registered in the manifest.
fn with_progress_component() -> tempfile::TempDir {
    let dir = edited("spec.yaml", |text| {
        text.replacen(
            "components:\n- button",
            "components:\n- progress\n- button",
            1,
        )
    });
    fs::write(
        dir.path().join("components/progress.yaml"),
        "primitive: progress\nmantine:\n  component: Progress\n  defaultProps:\n    size: sm\n",
    )
    .unwrap();
    dir
}

fn generated() -> Generated {
    mantine(&fixture(), true).unwrap()
}

fn block<'a>(css: &'a str, selector: &str) -> &'a str {
    let start = css.find(&format!("{selector} {{\n")).unwrap();
    let rest = &css[start..];
    &rest[..rest.find("}\n").unwrap()]
}

fn invalid(dir: &Path) -> String {
    match mantine(dir, true) {
        Err(Error::Invalid(message)) => message,
        other => panic!("expected an invalid spec, got {other:?}"),
    }
}

#[test]
fn a_palette_becomes_a_ten_shade_tuple() {
    let theme = generated().theme;
    let row = theme
        .lines()
        .find(|l| l.trim_start().starts_with("accent: ["))
        .unwrap();
    assert_eq!(row.matches("'#").count(), 10);
    assert!(row.contains("'#f2f0ff'") && row.ends_with("'#33267a'],"));
}

#[test]
fn a_palette_without_ten_shades_is_refused() {
    let dir = edited("tokens/base.tokens.json", |text| {
        let mut tokens: serde_json::Value = serde_json::from_str(&text).unwrap();
        tokens["color"]["accent"]
            .as_object_mut()
            .unwrap()
            .shift_remove("9");
        tokens.to_string()
    });
    assert_eq!(
        invalid(dir.path()),
        "palette color.accent must be ten colour tokens 0-9"
    );
}

#[test]
fn a_palette_that_differs_by_theme_is_refused() {
    let dir = edited("tokens/dark.tokens.json", |text| {
        text.replacen(
            "\"color\": {",
            "\"color\": {\n    \"accent\": {\"0\": {\"$value\": \"#000000\"}},",
            1,
        )
    });
    assert_eq!(
        invalid(dir.path()),
        "palette color.accent differs between light and dark"
    );
}

#[test]
fn aliases_resolve_per_theme() {
    let tokens = generated().tokens;
    assert!(block(&tokens, ":root").contains("  --jinni-color-primary: #6246d9;\n"));
    assert!(
        block(&tokens, "[data-mantine-color-scheme=dark]")
            .contains("  --jinni-color-primary: #7b65fb;\n")
    );
    assert!(!tokens.contains("{color."), "an alias reached the CSS");
}

#[test]
fn dark_values_stay_out_of_root() {
    let tokens = generated().tokens;
    let root = block(&tokens, ":root");
    for (var, dark) in [
        ("surface", "#16161f"),
        ("ink", "#f1f1f6"),
        ("line", "#32323f"),
        ("primary", "#7b65fb"),
    ] {
        let line = format!("--jinni-color-{var}: {dark};");
        assert!(!root.contains(&line), "{line} leaked into :root");
    }
    let dark = block(&tokens, "[data-mantine-color-scheme=dark]");
    assert!(
        !dark.contains("accent"),
        "unchanged tokens repeat in the dark block"
    );
}

#[test]
fn both_files_carry_the_spec_stamp() {
    let stamp = stamp(&fixture()).unwrap();
    let Generated { theme, tokens } = generated();
    assert!(theme.starts_with(&format!("// sha256:{stamp}\n")));
    assert!(tokens.starts_with(&format!("/* sha256:{stamp} */\n")));
    let dir = edited("tokens/dark.tokens.json", |text| {
        text.replace("#16161f", "#16161e")
    });
    assert!(!mantine(dir.path(), true).unwrap().theme.contains(&stamp));
}

#[test]
fn font_names_are_quoted_only_when_they_are_not_identifiers() {
    let theme = generated().theme;
    assert!(theme.contains("  fontFamilyMonospace: '\"Geist Mono\", ui-monospace, monospace',\n"));
    assert!(theme.contains("  fontFamily: 'Geist, system-ui, sans-serif',\n"));
}

#[test]
fn a_mantine_value_that_differs_by_theme_is_refused() {
    let dir = edited("tokens/dark.tokens.json", |text| {
        text.replacen(
            "\"color\": {",
            "\"shadow\": {\"sm\": {\"$value\": {\"color\": \"#000000\", \"offsetX\": {\"value\": 0, \"unit\": \"px\"}, \"offsetY\": {\"value\": 1, \"unit\": \"px\"}, \"blur\": {\"value\": 2, \"unit\": \"px\"}, \"spread\": {\"value\": 0, \"unit\": \"px\"}}}},\n  \"color\": {",
            1,
        )
    });
    assert_eq!(
        invalid(dir.path()),
        "the Mantine theme differs between light and dark at `shadows: { sm: '0px 1px 2px 0px #16151f14' },`"
    );
}

/// The selectors of every component rule, and each `var()` they use that `:root` does not declare.
fn component_rules(tokens: &str) -> (Vec<&str>, Vec<&str>) {
    let root = block(tokens, ":root");
    let rules = &tokens[tokens.find("\n.").unwrap() + 1..];
    let selectors = rules
        .split("\n\n")
        .map(|r| &r[..r.find(" {").unwrap()])
        .collect();
    let undeclared = rules
        .split("var(")
        .skip(1)
        .map(|rest| &rest[..rest.find(')').unwrap()])
        .filter(|var| !root.contains(&format!("  {var}: ")))
        .collect();
    (selectors, undeclared)
}

/// jinni's design spec, a sibling checkout unless `JINNI_DESIGN` names it.
fn jinni_design() -> Option<PathBuf> {
    let dir = std::env::var_os("JINNI_DESIGN").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../jinni/design"),
        PathBuf::from,
    );
    dir.join("spec.yaml").exists().then_some(dir)
}

#[test]
fn every_variable_a_component_rule_uses_is_declared() {
    let combined = edited("components/button.yaml", |text| {
        text + "variant_states:\n  filled:\n    disabled:\n      background: '{color.line}'\n"
    });
    let mut specs = vec![fixture(), combined.path().to_owned()];
    match jinni_design() {
        Some(dir) => specs.push(dir),
        None => eprintln!("jinni/design not found; set JINNI_DESIGN to check it"),
    }
    let mut kinds = [false; 4];
    for dir in specs {
        let tokens = mantine(&dir, true).unwrap().tokens;
        let (selectors, undeclared) = component_rules(&tokens);
        assert!(
            undeclared.is_empty(),
            "{} uses undeclared {undeclared:?}",
            dir.display()
        );
        for s in selectors {
            let (v, st) = (s.contains("[data-variant="), s.contains("[data-state="));
            kinds[usize::from(v) + 2 * usize::from(st)] = true;
        }
    }
    assert_eq!(kinds, [true; 4], "props, variant, state and combined rules");
}

#[test]
fn a_progress_primitive_component_maps_to_mantines_progress() {
    let dir = with_progress_component();
    let theme = mantine(dir.path(), true).unwrap().theme;
    assert!(
        theme.contains("import { Button, Card, Progress, createTheme } from '@mantine/core'\n")
    );
    assert!(theme.contains("    Progress: Progress.extend({ defaultProps: { size: 'sm' } }),\n"));
}

#[test]
fn variant_and_state_names_that_are_not_identifiers_are_quoted() {
    let dir = edited("components/button.yaml", |text| {
        text.replace("  subtle:", "  2xl:")
            .replace("  disabled:", "  with space:")
            + "variant_states:\n  2xl:\n    with space:\n      background: '{color.line}'\n"
    });
    let tokens = mantine(dir.path(), true).unwrap().tokens;
    assert!(tokens.contains(".jinni-button[data-variant=\"2xl\"] {\n"));
    assert!(tokens.contains(".jinni-button[data-variant=\"2xl\"][data-state=\"with space\"] {\n"));
    assert!(tokens.contains(".jinni-button[data-variant=filled] {\n"));
}

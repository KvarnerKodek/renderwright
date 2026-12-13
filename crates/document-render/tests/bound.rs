use std::path::Path;

use renderwright_document_render::{Cell, Target, html};
use renderwright_spec::load;

fn gallery(breakpoint: &str, theme: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/design-systems/base");
    let spec = load(&dir).unwrap();
    let cell = Cell {
        target: Target::Screen("gallery".into()),
        breakpoint: breakpoint.into(),
        theme: theme.into(),
    };
    html(&spec, &cell).unwrap()
}

#[test]
fn fixtures_fill_the_bound_text_and_repeat_the_rows() {
    let doc = gallery("desktop", "light");
    assert!(doc.contains("Review the draft"), "each did not repeat");
    assert!(doc.contains("1,420"), "number filter missing");
    assert!(doc.contains("Untitled"), "default filter missing");
    assert!(!doc.contains("{{"), "an unexpanded template remains");
}

#[test]
fn actions_and_selection_reach_the_markup() {
    let doc = gallery("desktop", "light");
    assert!(doc.contains("data-rw-action"));
    assert!(doc.contains("data-rw-state=\"selected\""));
}

#[test]
fn the_shell_nav_and_chart_render() {
    let doc = gallery("mobile", "dark");
    assert!(doc.contains("data-rw-primitive=\"shell\""));
    assert!(doc.contains("<svg"));
    assert!(doc.contains("max-width:899px"));
}

#[test]
fn inputs_slots_and_methods_reach_the_markup() {
    let doc = gallery("ipad-portrait", "light");
    assert!(doc.contains("<input"));
    assert!(doc.contains("name=\"label\""));
    assert!(doc.contains("data-rw-primitive=\"slot\""));
    assert!(
        doc.contains("&quot;method&quot;:&quot;put&quot;") || doc.contains("\"method\":\"put\"")
    );
}

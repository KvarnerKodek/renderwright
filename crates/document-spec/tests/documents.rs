use std::fs;
use std::path::Path;

use renderwright_document_spec::{Error, Spec, load, read, save, validate};

const TOKENS: &str = r##"{"color":{"$type":"color","ink":{"$value":"#000000"}},"space":{"$type":"dimension","1":{"$value":{"value":4,"unit":"px"}}},"rule":{"$type":"border","thin":{"$value":{"color":"{color.ink}","width":{"value":1,"unit":"px"},"style":"solid"}}}}"##;

fn write(dir: &Path, file: &str, contents: &str) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn spec_dir(figure: &str, svg: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "spec.yaml",
        "name: doc\nbreakpoints:\n  a4:\n    width: 794\n    height: 1123\n    paper: true\n  wide:\n    width: 1280\n    height: 800\nthemes:\n- light\ncomponents:\n- sheet\n- plan\n- grid\n- row\n- cell\n- checks\n- check\nscreens:\n- home\n",
    );
    write(dir.path(), "tokens/light.tokens.json", TOKENS);
    write(
        dir.path(),
        "components/sheet.yaml",
        "primitive: stack\nprops:\n  gap: '{space.1}'\n",
    );
    write(
        dir.path(),
        "components/plan.yaml",
        &format!("primitive: figure\nprops:\n  src: {figure}\n"),
    );
    write(dir.path(), "components/grid.yaml", "primitive: table\n");
    write(dir.path(), "components/row.yaml", "primitive: row\n");
    write(
        dir.path(),
        "components/cell.yaml",
        "primitive: cell\nprops:\n  rule: '{rule.thin}'\n  textalign: end\n  width: '{space.1}'\n  head: true\n",
    );
    write(
        dir.path(),
        "components/checks.yaml",
        "primitive: list\nprops:\n  columns: 2\n",
    );
    write(dir.path(), "components/check.yaml", "primitive: item\n");
    write(
        dir.path(),
        "screens/home.yaml",
        "title: Home\nbody:\n- component: sheet\n  children:\n  - component: plan\n  - component: grid\n    children:\n    - component: row\n      children:\n      - component: cell\n        text: '1'\n        props:\n          span: 2\n  - component: checks\n    children:\n    - component: check\n      text: ok\n",
    );
    write(dir.path(), "assets/plan.svg", svg);
    dir
}

fn problems(spec: &Spec) -> Vec<String> {
    validate(spec).iter().map(ToString::to_string).collect()
}

const SVG: &str = "<svg viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>";

#[test]
fn a_document_spec_with_tables_lists_figures_and_paper_loads() {
    let dir = spec_dir("assets/plan.svg", SVG);
    let spec = load(dir.path()).unwrap_or_else(|e| panic!("{e}"));
    assert!(spec.breakpoints["a4"].paper);
    assert!(!spec.breakpoints["wide"].paper);
    assert_eq!(spec.assets.keys().collect::<Vec<_>>(), ["assets/plan.svg"]);
}

#[test]
fn assets_and_paper_survive_a_save() {
    let dir = spec_dir("assets/plan.svg", SVG);
    let spec = read(dir.path()).unwrap();
    let copy = tempfile::tempdir().unwrap();
    save(&spec, copy.path()).unwrap();
    assert_eq!(read(copy.path()).unwrap(), spec);
    let manifest = fs::read_to_string(copy.path().join("spec.yaml")).unwrap();
    assert!(manifest.contains("paper: true"));
    assert_eq!(
        manifest.matches("paper").count(),
        1,
        "a flat breakpoint omits paper"
    );
}

#[test]
fn a_figure_must_name_an_svg_under_assets() {
    let missing = spec_dir("assets/none.svg", SVG);
    let found = problems(&read(missing.path()).unwrap());
    assert!(
        found
            .iter()
            .any(|p| p.contains("props.src") && p.contains("an svg file under assets/")),
        "{found:?}"
    );
    let png = spec_dir("https://example.test/plan.png", SVG);
    let found = problems(&read(png.path()).unwrap());
    assert!(found.iter().any(|p| p.contains("props.src")), "{found:?}");
}

#[test]
fn an_svg_with_a_script_is_refused() {
    for bad in [
        "<svg><script>alert(1)</script></svg>",
        "<svg><a href=\"javascript:alert(1)\"/></svg>",
        "<svg><foreignObject/></svg>",
    ] {
        let dir = spec_dir("assets/plan.svg", bad);
        let found = problems(&read(dir.path()).unwrap());
        assert!(
            found.iter().any(|p| p.contains("an svg without scripts")),
            "{bad}: {found:?}"
        );
    }
}

#[test]
fn a_src_under_assets_must_exist() {
    let dir = spec_dir("assets/plan.svg", SVG);
    write(
        dir.path(),
        "components/sheet.yaml",
        "primitive: media\nprops:\n  src: assets/photo.png\n",
    );
    let found = problems(&read(dir.path()).unwrap());
    assert!(
        found
            .iter()
            .any(|p| p.contains("a file under assets/") && p.contains("assets/photo.png")),
        "{found:?}"
    );
}

#[test]
fn a_span_outside_its_range_is_refused() {
    let dir = spec_dir("assets/plan.svg", SVG);
    let screen = fs::read_to_string(dir.path().join("screens/home.yaml"))
        .unwrap()
        .replace("span: 2", "span: 13");
    write(dir.path(), "screens/home.yaml", &screen);
    match load(dir.path()) {
        Err(Error::Invalid(found)) => assert!(
            found
                .iter()
                .any(|d| d.to_string().contains("a whole number from 1 to 12")),
            "{found:?}"
        ),
        other => panic!("{other:?}"),
    }
}

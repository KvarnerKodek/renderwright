use std::path::Path;

use renderwright_cli::{Command, cell, parse, run};
use renderwright_render::Target;
use renderwright_spec::load;

fn base() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/documents/report")
        .display()
        .to_string()
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(ToString::to_string).collect()
}

fn set_chrome() {
    let chrome = std::process::Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/chromium.sh"),
    )
    .output()
    .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    unsafe {
        std::env::set_var(
            "RENDERWRIGHT_CHROME",
            String::from_utf8(chrome.stdout).unwrap().trim(),
        )
    };
}

#[test]
fn a_command_takes_a_directory_a_screen_and_options() {
    let a = parse(args(&[
        "pdf",
        "specs",
        "summary",
        "--theme",
        "dark",
        "--breakpoint",
        "a4-portrait",
        "-o",
        "out.pdf",
    ]))
    .unwrap();
    assert_eq!(a.command, Command::Pdf);
    assert_eq!(a.screen, "summary");
    assert_eq!(a.theme.as_deref(), Some("dark"));
    assert_eq!(a.breakpoint.as_deref(), Some("a4-portrait"));
    assert_eq!(a.out.as_deref(), Some(Path::new("out.pdf")));
}

#[test]
fn bad_input_is_named() {
    for (words, wanted) in [
        (vec!["draw", "d", "s"], "unknown command"),
        (vec!["png", "d"], "expected <spec-dir> <screen>"),
        (vec!["png", "d", "s", "--zoom"], "unknown flag --zoom"),
        (vec!["png", "d", "s", "--theme"], "--theme needs a value"),
        (
            vec!["check", "d", "s", "--outline", "L9"],
            "unknown level `L9`",
        ),
        (vec!["fmt", "d", "s"], "expected <spec-dir>"),
    ] {
        let error = parse(args(&words)).unwrap_err();
        assert!(error.contains(wanted), "{words:?}: {error}");
    }
}

#[test]
fn a_pdf_defaults_to_the_first_paper_breakpoint_and_the_first_theme() {
    let spec = load(Path::new(&base())).unwrap();
    let chosen = cell(&spec, &parse(args(&["pdf", "d", "summary"])).unwrap()).unwrap();
    assert_eq!(chosen.breakpoint, "a4-portrait");
    assert_eq!(chosen.theme, "light");
    assert_eq!(chosen.target, Target::Screen("summary".into()));
    let named = parse(args(&[
        "png",
        "d",
        "details",
        "--theme",
        "dark",
        "--breakpoint",
        "a4-landscape",
    ]))
    .unwrap();
    let chosen = cell(&spec, &named).unwrap();
    assert_eq!(
        (chosen.breakpoint.as_str(), chosen.theme.as_str()),
        ("a4-landscape", "dark")
    );
    for (words, wanted) in [
        (vec!["png", "d", "none"], "no screen `none`"),
        (
            vec!["png", "d", "summary", "--theme", "sepia"],
            "no theme `sepia`",
        ),
        (
            vec!["png", "d", "summary", "--breakpoint", "phone"],
            "no breakpoint `phone`",
        ),
    ] {
        let error = cell(&spec, &parse(args(&words)).unwrap()).unwrap_err();
        assert!(error.contains(wanted), "{words:?}: {error}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn html_needs_no_browser() {
    let a = parse(args(&["html", &base(), "summary"])).unwrap();
    let out = run(&a).await.unwrap();
    let html = String::from_utf8(out.bytes).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("Sample report"));
}

#[tokio::test(flavor = "multi_thread")]
async fn pdf_png_and_check_render_through_one_browser_each() {
    set_chrome();
    let pdf = run(&parse(args(&["pdf", &base(), "details"])).unwrap())
        .await
        .unwrap();
    assert!(pdf.bytes.starts_with(b"%PDF-"));
    let png = run(&parse(args(&["png", &base(), "details"])).unwrap())
        .await
        .unwrap();
    assert_eq!(&png.bytes[..8], b"\x89PNG\r\n\x1a\n");
    let check = run(&parse(args(&[
        "check",
        &base(),
        "details",
        "--breakpoint",
        "a4-portrait",
        "--outline",
        "L0",
    ]))
    .unwrap())
    .await
    .unwrap();
    assert!(!check.failed, "{}", check.report);
    assert!(check.report.contains("no issues"));
    assert!(check.report.contains("screens/details/a4-portrait/light"));
}

#[tokio::test(flavor = "multi_thread")]
async fn fmt_rewrites_a_spec_in_canonical_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut source = load(Path::new(&base())).unwrap();
    source.extends.clear();
    source.overrides = Default::default();
    source.origin = Default::default();
    renderwright_spec::save(&source, dir.path()).unwrap();
    let screen = dir.path().join("screens/summary.yaml");
    let tidy = std::fs::read_to_string(&screen).unwrap();
    std::fs::write(&screen, with_blank_lines(&tidy)).unwrap();
    let a = parse(args(&["fmt", &dir.path().display().to_string()])).unwrap();
    let out = run(&a).await.unwrap();
    assert!(out.report.starts_with("formatted"));
    assert_eq!(std::fs::read_to_string(&screen).unwrap(), tidy);
}

fn with_blank_lines(yaml: &str) -> String {
    yaml.replace("\n", "\n\n")
}

#[tokio::test]
async fn css_exports_inherited_theme_without_screen_or_browser() {
    let mut a = parse(args(&["css", &base(), "--theme", "light"])).unwrap();
    let light = String::from_utf8(run(&a).await.unwrap().bytes).unwrap();
    assert!(light.starts_with(":root{"));
    assert!(light.contains(r"--rw-type\.body:"));
    a.theme = Some("dark".into());
    let dark = run(&a).await.unwrap().bytes;
    assert_ne!(light.as_bytes(), dark);
    a.theme = None;
    assert_eq!(run(&a).await.unwrap().bytes, light.as_bytes());
    a.theme = Some("unknown".into());
    assert!(run(&a).await.err().unwrap().contains("no theme"));
}

#[tokio::test]
async fn studio_and_catalog_use_the_native_spec_offline() {
    let catalog = parse(args(&["catalog", &base()])).unwrap();
    let output = run(&catalog).await.unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.bytes).unwrap();
    assert!(value["fonts"].as_str().unwrap().contains("data:font/woff2"));
    assert!(
        value["fragments"]["summary"]
            .as_str()
            .unwrap()
            .contains("data-rw-component")
    );
    assert!(
        value["samples"]["button"]
            .as_str()
            .unwrap()
            .contains("button")
    );
    let page = parse(args(&["studio", &base()])).unwrap();
    let html = String::from_utf8(run(&page).await.unwrap().bytes).unwrap();
    assert!(html.contains("Renderwright Studio"));
    assert!(html.contains("allow-same-origin"));
    assert!(!html.contains("allow-scripts"));
}

#[tokio::test]
async fn fragment_and_full_stylesheet_support_embedded_web_shells() {
    let frag = parse(args(&["fragment", &base(), "summary", "--theme", "light"])).unwrap();
    assert_eq!(frag.command, Command::Fragment);
    let markup = String::from_utf8(run(&frag).await.unwrap().bytes).unwrap();
    assert!(markup.contains("data-rw-component"));
    assert!(!markup.contains("<!doctype html>"));
    assert!(!markup.contains("<body"));

    let tokens_only = parse(args(&["css", &base(), "--theme", "light"])).unwrap();
    let tokens_css = String::from_utf8(run(&tokens_only).await.unwrap().bytes).unwrap();
    assert!(tokens_css.starts_with(":root{"));
    assert!(!tokens_css.contains("[data-rw-component="));

    let full = parse(args(&["css", &base(), "--theme", "light", "--components"])).unwrap();
    assert!(full.components);
    let full_css = String::from_utf8(run(&full).await.unwrap().bytes).unwrap();
    assert!(full_css.starts_with(":root{"));
    assert!(full_css.contains("[data-rw-component="));
}

#[tokio::test]
async fn fragment_emits_link_target_rel_and_nav_label() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("tokens")).unwrap();
    std::fs::create_dir_all(dir.path().join("components")).unwrap();
    std::fs::create_dir_all(dir.path().join("screens")).unwrap();
    std::fs::write(
        dir.path().join("spec.yaml"),
        "name: shell-test\nthemes: [light]\nbreakpoints:\n  desktop: {width: 1440, height: 900, fluid: true}\ncomponents: [bar, ext]\nscreens: [header]\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("tokens/light.tokens.json"),
        r##"{"color":{"$type":"color","ink":{"$value":"#0A1C36"}}}"##,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("components/bar.yaml"),
        "primitive: nav\nprops:\n  label: Primary\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("components/ext.yaml"),
        "primitive: link\nprops:\n  color: \"{color.ink}\"\n  target: _blank\n  rel: noopener\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("screens/header.yaml"),
        "title: Header\nbody:\n  - component: bar\n    children:\n      - component: ext\n        text: Bearing\n        props:\n          href: https://company.seatropy.com/#Compute\n",
    )
    .unwrap();

    let frag = parse(args(&[
        "fragment",
        dir.path().to_str().unwrap(),
        "header",
        "--theme",
        "light",
    ]))
    .unwrap();
    let markup = String::from_utf8(run(&frag).await.unwrap().bytes).unwrap();
    assert!(markup.contains(r#"aria-label="Primary""#));
    assert!(markup.contains(r#"href="https://company.seatropy.com/#Compute""#));
    assert!(markup.contains(r#"target="_blank""#));
    assert!(markup.contains(r#"rel="noopener""#));
}

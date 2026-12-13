use std::path::{Path, PathBuf};

use renderwright_document_render::{Browser, Cell, Issue, Target, html};
use renderwright_spec::{Spec, load};

fn base() -> Spec {
    load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/documents/report"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn cell(screen: &str, breakpoint: &str, theme: &str) -> Cell {
    Cell {
        target: Target::Screen(screen.to_owned()),
        breakpoint: breakpoint.to_owned(),
        theme: theme.to_owned(),
    }
}

fn chrome() -> PathBuf {
    let chrome = std::process::Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/chromium.sh"),
    )
    .output()
    .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    PathBuf::from(String::from_utf8(chrome.stdout).unwrap().trim())
}

fn pages(pdf: &[u8]) -> usize {
    let text = String::from_utf8_lossy(pdf);
    text.matches("/Type /Page").count() - text.matches("/Type /Pages").count()
}

#[test]
fn a_paper_breakpoint_prints_at_its_size_and_a_screen_one_does_not() {
    let spec = base();
    let paper = html(&spec, &cell("summary", "a4-portrait", "light")).unwrap();
    assert!(paper.contains("@page{size:794px 1123px;margin:0}"));
    assert!(paper.contains("print-color-adjust:exact"));
    let mut flat = spec;
    flat.breakpoints["a4-portrait"].paper = false;
    let screen = html(&flat, &cell("summary", "a4-portrait", "light")).unwrap();
    assert!(!screen.contains("@page"));
}

#[test]
fn tables_lists_and_figures_render_as_their_elements() {
    let html = html(&base(), &cell("details", "a4-portrait", "light")).unwrap();
    for tag in ["<table", "<tr", "<th", "<td", "<ul", "<li", "<figure"] {
        assert!(html.contains(tag), "no {tag}");
    }
    assert!(html.contains("data-rw-primitive=\"table\""));
    assert!(html.contains("text-align:end") || html.contains("text-align:start"));
}

#[test]
fn a_figure_is_inlined_without_its_prolog_so_the_theme_reaches_it() {
    let mut spec = base();
    let svg = "<?xml version=\"1.0\"?>\n<svg viewBox=\"0 0 1 1\"><rect/></svg>\n";
    spec.assets
        .insert("assets/marker.svg".into(), svg.as_bytes().to_vec());
    let html = html(&spec, &cell("summary", "a4-portrait", "light")).unwrap();
    assert!(html.contains("<svg viewBox=\"0 0 1 1\"><rect/></svg></figure>"));
    assert!(!html.contains("<?xml"));
}

#[test]
fn an_asset_image_becomes_a_data_uri() {
    let html = html(&base(), &cell("summary", "a4-portrait", "light")).unwrap();
    assert!(html.contains("src=\"data:image/png;base64,"));
    assert!(!html.contains("assets/render.png"));
}

#[test]
fn both_themes_render_the_same_nodes() {
    let spec = base();
    let strip = |theme: &str| {
        let html = html(&spec, &cell("summary", "a4-portrait", theme)).unwrap();
        html.split_once("</style>").unwrap().1.to_owned()
    };
    assert_eq!(strip("light"), strip("dark"));
}

#[tokio::test(flavor = "multi_thread")]
async fn each_paper_document_is_three_clean_pages_in_both_themes_and_locales() {
    let browser = Browser::launch(chrome()).await.unwrap();
    for (screen, locale, theme) in matrix_cells() {
        {
            let mut spec = base();
            spec.locale = Some(locale.to_owned());
            let cell = cell(screen, "a4-portrait", theme);
            let export = browser.export(&spec, &cell, None).await.unwrap();
            let issues: Vec<_> = export
                .tree
                .issues()
                .iter()
                .map(|(n, i)| format!("{}: {i}", n.label()))
                .collect();
            assert!(issues.is_empty(), "{cell}: {issues:?}");
            let pdf = browser.pdf(&spec, &cell).await.unwrap();
            assert!(pdf.starts_with(b"%PDF-"));
            assert_eq!(pages(&pdf), 3, "{cell} {locale}");
        }
    }
    browser.close().await;
}

fn matrix_cells() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut out = Vec::new();
    for screen in ["summary", "details"] {
        for locale in ["en", "fr"] {
            for theme in ["light", "dark"] {
                out.push((screen, locale, theme));
            }
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn content_below_the_page_is_an_issue_on_a_paper_breakpoint_only() {
    let mut spec = base();
    spec.breakpoints["a4-portrait"].height = 800;
    let browser = Browser::launch(chrome()).await.unwrap();
    let cell = cell("summary", "a4-portrait", "light");
    let export = browser.export(&spec, &cell, None).await.unwrap();
    let overflow = export
        .tree
        .issues()
        .into_iter()
        .find_map(|(node, issue)| match issue {
            Issue::Overflow {
                room: 2400,
                content,
                ..
            } => Some((node.label(), *content)),
            _ => None,
        });
    let (node, content) = overflow.expect("no page overflow reported");
    assert_eq!(node, "book");
    assert!(content > 2400);
    spec.breakpoints["a4-portrait"].paper = false;
    let export = browser.export(&spec, &cell, None).await.unwrap();
    assert!(
        export
            .tree
            .issues()
            .iter()
            .all(|(_, i)| !matches!(i, Issue::Overflow { room: 800, .. })),
        "a screen may scroll"
    );
    browser.close().await;
}

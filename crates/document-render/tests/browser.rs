use std::path::{Path, PathBuf};
use std::time::Instant;

use renderwright_document_render::{
    Browser, Cell, ORIGIN, RENDER_BUDGET, Request, Shot, Target, matrix,
};
use renderwright_spec::{Spec, load, save};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/application")
        .join(name)
}

async fn browser() -> Browser {
    let chrome = std::process::Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/chromium.sh"),
    )
    .output()
    .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    let chrome = String::from_utf8(chrome.stdout).unwrap();
    Browser::launch(chrome.trim()).await.unwrap()
}

fn home(breakpoint: &str, theme: &str) -> Cell {
    Cell {
        target: Target::Screen("home".to_owned()),
        breakpoint: breakpoint.to_owned(),
        theme: theme.to_owned(),
    }
}

fn size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (be(16), be(20))
}

fn blocked(shot: &Shot) -> Vec<&str> {
    let mut urls: Vec<_> = shot
        .requests
        .iter()
        .filter(|r| !r.served)
        .map(|r| r.url.as_str())
        .collect();
    urls.sort();
    urls
}

#[tokio::test(flavor = "multi_thread")]
async fn two_renders_of_one_spec_are_byte_identical() {
    for (name, cell, between) in [
        ("minimal", home("desktop", "dark"), home("mobile", "light")),
        ("layout", home("desktop", "dark"), home("mobile", "dark")),
        ("layout", home("mobile", "dark"), home("desktop", "dark")),
    ] {
        let spec = load(&example(name)).unwrap();
        let warm = browser().await;
        let first = warm.render(&spec, &cell).await.unwrap();
        warm.render(&spec, &between).await.unwrap();
        let again = warm.render(&spec, &cell).await.unwrap();
        warm.close().await;
        let cold = browser().await;
        let fresh = cold.render(&spec, &cell).await.unwrap();
        cold.close().await;
        assert!(
            first.png == again.png,
            "{name} {cell}: a warm browser renders the same bytes"
        );
        assert!(
            first.png == fresh.png,
            "{name} {cell}: a fresh browser renders the same bytes"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_matrix_cell_renders() {
    let spec = load(&example("minimal")).unwrap();
    let browser = browser().await;
    let mut pngs = Vec::new();
    for cell in matrix(&spec) {
        let shot = browser.render(&spec, &cell).await.unwrap();
        let breakpoint = &spec.breakpoints[&cell.breakpoint];
        let (width, height) = size(&shot.png);
        assert_eq!(width, breakpoint.width, "{cell}");
        assert!(height >= breakpoint.height, "{cell}");
        assert_eq!(blocked(&shot), Vec::<&str>::new(), "{cell}");
        assert!(
            shot.requests
                .iter()
                .any(|r| r.url.ends_with("/v1/fonts/Inter.woff2")),
            "{cell} renders with the vendored font"
        );
        pngs.push(shot.png);
    }
    browser.close().await;
    let distinct: std::collections::BTreeSet<_> = pngs.iter().collect();
    assert_eq!(distinct.len(), pngs.len(), "every cell renders differently");
}

#[tokio::test(flavor = "multi_thread")]
async fn fonts_are_served_locally_and_the_network_is_blocked() {
    const REMOTE_FONT: &str = "https://fonts.gstatic.com/s/roboto/v30/roboto.woff2";
    const REMOTE_IMAGE: &str = "https://example.com/hero.png";
    let page = |family: &str| {
        format!(
            "<!doctype html><html><head><style>\
             @font-face{{font-family:Remote;src:url({REMOTE_FONT})}}\
             p{{font:32px {family}}}</style></head>\
             <body><p>Renderwright 0123</p><img src=\"{REMOTE_IMAGE}\" alt=\"\"></body></html>"
        )
    };
    let browser = browser().await;
    let sans = browser.render_html(&page("Inter"), 400, 200).await.unwrap();
    let mono = browser
        .render_html(&page("\"JetBrains Mono\""), 400, 200)
        .await
        .unwrap();
    let remote = browser
        .render_html(&page("Remote, Inter"), 400, 200)
        .await
        .unwrap();
    browser.close().await;

    let served = |url: &str| Request {
        url: url.to_owned(),
        served: true,
    };
    assert!(sans.requests.contains(&served(&format!("{ORIGIN}/"))));
    assert!(
        sans.requests
            .contains(&served(&format!("{ORIGIN}/v1/fonts/Inter.woff2")))
    );
    assert!(
        mono.requests
            .contains(&served(&format!("{ORIGIN}/v1/fonts/JetBrainsMono.woff2")))
    );
    assert!(
        sans.png != mono.png,
        "each vendored font renders its own glyphs"
    );
    assert_eq!(blocked(&sans), [REMOTE_IMAGE]);
    assert_eq!(blocked(&remote), [REMOTE_IMAGE, REMOTE_FONT]);
    assert!(
        remote.png == sans.png,
        "a blocked font falls back to the vendored one"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_layout_screen_renders_within_budget_after_a_spec_change() {
    let browser = browser().await;
    for breakpoint in ["desktop", "mobile"] {
        let dir = tempfile::tempdir().unwrap();
        save(&load(&example("layout")).unwrap(), dir.path()).unwrap();
        let cell = home(breakpoint, "dark");
        let before = browser
            .render(&load(dir.path()).unwrap(), &cell)
            .await
            .unwrap();

        let screen = dir.path().join("components/hero_media.yaml");
        let yaml = std::fs::read_to_string(&screen).unwrap();
        std::fs::write(&screen, yaml.replace("Get started", "Continue")).unwrap();
        let started = Instant::now();
        let spec: Spec = load(dir.path()).unwrap();
        let after = browser.render(&spec, &cell).await.unwrap();
        let elapsed = started.elapsed();

        println!("layout {cell} after a spec change: {elapsed:?}");
        assert!(
            after.png != before.png,
            "{cell}: the change shows in the render"
        );
        assert!(
            elapsed <= RENDER_BUDGET,
            "{cell}: {elapsed:?} exceeds the {RENDER_BUDGET:?} budget"
        );
    }
    browser.close().await;
}

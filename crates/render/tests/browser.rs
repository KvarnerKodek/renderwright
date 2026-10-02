use std::path::{Path, PathBuf};
use std::time::Instant;

use renderwright_render::{Browser, Cell, RENDER_BUDGET, Shot, Target, matrix};
use renderwright_spec::{Spec, load, save};

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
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
        ("spacex", home("desktop", "dark"), home("mobile", "dark")),
        ("spacex", home("mobile", "dark"), home("desktop", "dark")),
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
async fn breakpoints_snapshotted_at_once_render_in_separate_browser_processes() {
    let profiles = || {
        let prefix = format!("renderwright-{}-", std::process::id());
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter(|entry| {
                let entry = entry.as_ref().unwrap();
                entry.file_name().to_string_lossy().starts_with(&prefix)
            })
            .count()
    };
    let spec = load(&example("seatropy")).unwrap();
    let cells = [home("desktop", "dark"), home("mobile", "dark")];
    let browser = browser().await;
    let mut alone = Vec::new();
    for cell in &cells {
        alone.push(browser.render(&spec, cell).await.unwrap());
    }
    let snapshots =
        futures::future::join_all(cells.iter().map(|cell| browser.snapshot(&spec, cell, None))).await;
    let processes = profiles();
    browser.close().await;
    for ((cell, snapshot), shot) in cells.iter().zip(snapshots).zip(alone) {
        assert!(
            snapshot.unwrap().shot.png == shot.png,
            "{cell}: a concurrent snapshot renders the bytes of a render on its own"
        );
    }
    if std::thread::available_parallelism().map_or(1, |n| n.get()) >= 4 {
        assert_eq!(processes, 2, "each breakpoint gets its own browser process");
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
        assert_eq!(
            shot.requests,
            Vec::new(),
            "{cell}: the document and vendored fonts never touch the network"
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

    // The document and the vendored fonts are written straight into the page, so neither makes
    // a request at all; only remote resources reach the network, and those are blocked.
    assert!(
        sans.requests.iter().all(|r| !r.served),
        "nothing is served over the network any more"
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
async fn a_spacex_screen_renders_within_budget_after_a_spec_change() {
    let browser = browser().await;
    for breakpoint in ["desktop", "mobile"] {
        let dir = tempfile::tempdir().unwrap();
        save(&load(&example("spacex")).unwrap(), dir.path()).unwrap();
        let cell = home(breakpoint, "dark");
        let before = browser
            .render(&load(dir.path()).unwrap(), &cell)
            .await
            .unwrap();

        let screen = dir.path().join("components/hero_media.yaml");
        let yaml = std::fs::read_to_string(&screen).unwrap();
        std::fs::write(&screen, yaml.replace("Book a launch", "Book a flight")).unwrap();
        let started = Instant::now();
        let spec: Spec = load(dir.path()).unwrap();
        let after = browser.render(&spec, &cell).await.unwrap();
        let elapsed = started.elapsed();

        println!("spacex {cell} after a spec change: {elapsed:?}");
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

use std::path::{Path, PathBuf};

use renderwright_render::{Browser, Cell, Target};
use renderwright_spec::load;

#[cfg(target_os = "macos")]
fn processes(marker: &str) -> Vec<u32> {
    let ps = std::process::Command::new("ps")
        .args(["-axww", "-o", "pid=,command="])
        .output()
        .unwrap();
    assert!(ps.status.success());
    String::from_utf8_lossy(&ps.stdout)
        .lines()
        .filter(|line| line.contains(marker) && line.contains("--user-data-dir"))
        .filter_map(|line| line.split_whitespace().next()?.parse().ok())
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn processes(marker: &str) -> Vec<u32> {
    std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let pid = entry.file_name().to_string_lossy().parse().ok()?;
            let args = std::fs::read(entry.path().join("cmdline")).ok()?;
            String::from_utf8_lossy(&args)
                .contains(marker)
                .then_some(pid)
        })
        .collect()
}

#[tokio::test]
async fn closing_the_browser_kills_its_headless_process_tree() {
    let marker = format!("renderwright-{}-", std::process::id());
    let browser = browser().await;
    browser
        .render_html("<!doctype html><p>process cleanup</p>", 120, 80)
        .await
        .unwrap();
    assert!(
        !processes(&marker).is_empty(),
        "the headless process must start"
    );
    drop(browser);
    #[cfg(target_os = "macos")]
    for _ in 0..50 {
        if processes(&marker).is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(
        processes(&marker).is_empty(),
        "headless processes remain after close"
    );
}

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
    let spec = load(&example("layout")).unwrap();
    let cells = [home("desktop", "dark"), home("mobile", "dark")];
    let browser = browser().await;
    let mut alone = Vec::new();
    for cell in &cells {
        alone.push(browser.render(&spec, cell).await.unwrap());
    }
    let snapshots =
        futures::future::join_all(cells.iter().map(|cell| browser.snapshot(&spec, cell, None)))
            .await;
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

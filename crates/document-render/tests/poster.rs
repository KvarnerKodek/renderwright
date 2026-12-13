use std::path::Path;

use renderwright_document_render::{Browser, Cell, Target};
use renderwright_spec::load;

#[tokio::test(flavor = "multi_thread")]
async fn the_hero_poster_renders_from_the_spec_alone() {
    let spec =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/layout"))
            .unwrap();
    let chrome = std::process::Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/chromium.sh"),
    )
    .output()
    .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    let browser = Browser::launch(String::from_utf8(chrome.stdout).unwrap().trim())
        .await
        .unwrap();
    let cell = Cell {
        target: Target::Screen("home".to_owned()),
        breakpoint: "desktop".to_owned(),
        theme: "dark".to_owned(),
    };
    assert_eq!(spec.breakpoints["desktop"].width, 1280);
    let shot = browser.render(&spec, &cell).await.unwrap();
    let export = browser.export(&spec, &cell, None).await.unwrap();
    browser.close().await;

    let blocked: Vec<_> = shot.requests.iter().filter(|r| !r.served).collect();
    assert!(blocked.is_empty(), "blocked requests: {blocked:?}");
    let hero = export.tree.find("home").expect("no hero node #home");
    assert_eq!(
        (hero.bounds.width, hero.bounds.height),
        (1280, 720),
        "the poster did not decode at its natural 1280x720"
    );
}

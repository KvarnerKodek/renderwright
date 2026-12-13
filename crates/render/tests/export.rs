use std::path::{Path, PathBuf};

use renderwright_render::{Browser, BrowserError, Cell, Level, Target, TreeNode, matrix};
use renderwright_spec::{Screen, load, validate};

const LEVELS: [Level; 3] = [Level::L0, Level::L1, Level::L2];

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

async fn browser() -> Browser {
    let chrome = std::process::Command::new(manifest("../../tools/chromium.sh"))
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

fn button(variant: &str, state: &str) -> Cell {
    Cell {
        target: Target::Component {
            name: "button".to_owned(),
            variant: Some(variant.to_owned()),
            state: Some(state.to_owned()),
        },
        breakpoint: "mobile".to_owned(),
        theme: "light".to_owned(),
    }
}

/// Compares against `tests/golden/<name>`; `RENDERWRIGHT_BLESS=1` rewrites it instead.
fn golden(name: &str, actual: &str) {
    let name = match name {
        "button-secondary-disabled.L2.txt" if cfg!(target_os = "macos") => {
            "button-secondary-disabled.macos.L2.txt"
        }
        name => name,
    };
    let path = manifest("tests/golden").join(name);
    if std::env::var_os("RENDERWRIGHT_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
    }
    let expected =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(actual, expected, "{name} differs from its golden");
}

fn decode(png: &[u8]) -> (u32, u32, Vec<[u8; 4]>) {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let pixels = buf[..info.buffer_size()].as_chunks::<4>().0.to_vec();
    (info.width, info.height, pixels)
}

#[tokio::test(flavor = "multi_thread")]
async fn each_level_matches_its_golden() {
    let spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let browser = browser().await;
    for (name, cell) in [
        ("home-desktop-dark", home("desktop", "dark")),
        ("home-mobile-light", home("mobile", "light")),
        ("button-secondary-disabled", button("secondary", "disabled")),
    ] {
        let tree = browser.export(&spec, &cell, None).await.unwrap().tree;
        for level in LEVELS {
            golden(&format!("{name}.{level:?}.txt"), &tree.text(level));
        }
    }
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn lower_levels_leave_out_what_higher_ones_add() {
    let spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let browser = browser().await;
    for cell in matrix(&spec) {
        let tree = browser.export(&spec, &cell, None).await.unwrap().tree;
        let [l0, l1, l2] = LEVELS.map(|level| tree.text(level));
        for word in ["{", "box=", "flex=", "variant=", "state="] {
            assert!(!l0.contains(word), "{cell}: L0 has `{word}`:\n{l0}");
        }
        assert!(!l1.contains("box="), "{cell}: L1 has boxes:\n{l1}");
        for word in ["{", "flex="] {
            assert!(l1.contains(word), "{cell}: L1 lacks `{word}`:\n{l1}");
        }
        assert!(l2.contains("box="), "{cell}: L2 lacks boxes:\n{l2}");
    }
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_renders_give_identical_trees() {
    let spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let cells = matrix(&spec);
    let warm = browser().await;
    let mut first = Vec::new();
    for cell in &cells {
        first.push(warm.export(&spec, cell, None).await.unwrap().tree);
    }
    for (cell, tree) in cells.iter().zip(&first) {
        let again = warm.export(&spec, cell, None).await.unwrap().tree;
        assert_eq!(&again, tree, "{cell}: a warm browser gives the same tree");
    }
    warm.close().await;
    let cold = browser().await;
    let cell = home("desktop", "dark");
    let fresh = cold.export(&spec, &cell, None).await.unwrap().tree;
    cold.close().await;
    assert_eq!(fresh, first[cells.iter().position(|c| *c == cell).unwrap()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_is_the_render_and_the_export_of_one_page() {
    let browser = browser().await;
    for name in ["minimal", "layout"] {
        let spec = load(&manifest("../../fixtures/application").join(name)).unwrap();
        let cells = match name {
            "minimal" => matrix(&spec),
            _ => vec![home("desktop", "dark"), home("mobile", "dark")],
        };
        for cell in cells {
            let snapshot = browser.snapshot(&spec, &cell, None).await.unwrap();
            let shot = browser.render(&spec, &cell).await.unwrap();
            let export = browser.export(&spec, &cell, None).await.unwrap();
            assert!(
                snapshot.shot.png == shot.png,
                "{name} {cell}: the snapshot renders the same bytes"
            );
            assert_eq!(snapshot.shot.requests, shot.requests, "{name} {cell}");
            assert_eq!(
                snapshot.tree, export.tree,
                "{name} {cell}: the snapshot exports the same tree"
            );
        }
    }
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshots_crop_matches_the_standalone_exports_crop() {
    let spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let cell = home("desktop", "dark");
    let browser = browser().await;
    let snapshot = browser.snapshot(&spec, &cell, Some("cta")).await.unwrap();
    let export = browser.export(&spec, &cell, Some("cta")).await.unwrap();
    let missing = browser.snapshot(&spec, &cell, Some("nope")).await;
    browser.close().await;

    assert_eq!(snapshot.crop.unwrap(), export.crop.unwrap());
    assert!(matches!(missing, Err(BrowserError::NoNode(id)) if id == "nope"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crop_is_the_render_under_the_node_box() {
    let spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let cell = home("desktop", "dark");
    let browser = browser().await;
    let plain = browser.export(&spec, &cell, None).await.unwrap();
    let cropped = browser.export(&spec, &cell, Some("cta")).await.unwrap();
    let shot = browser.render(&spec, &cell).await.unwrap();
    let missing = browser.export(&spec, &cell, Some("nope")).await;
    browser.close().await;

    assert!(plain.crop.is_none(), "no PNG unless asked for");
    assert_eq!(plain.tree, cropped.tree);
    assert!(matches!(missing, Err(BrowserError::NoNode(id)) if id == "nope"));

    let cta: &TreeNode = cropped.tree.find("cta").unwrap();
    let b = cta.bounds;
    let (width, height, crop) = decode(&cropped.crop.unwrap());
    assert_eq!((i64::from(width), i64::from(height)), (b.width, b.height));

    let (page_width, _, page) = decode(&shot.png);
    let at = |x: i64, y: i64| page[(y * i64::from(page_width) + x) as usize];
    for y in 0..b.height {
        for x in 0..b.width {
            assert_eq!(
                crop[(y * b.width + x) as usize],
                at(b.x + x, b.y + y),
                "crop pixel {x},{y} is the render's pixel under the box"
            );
        }
    }

    let accent = [0x34, 0xe7, 0xb8, 0xff];
    let (mid_x, mid_y) = (b.x + b.width / 2, b.y + b.height / 2);
    for (inside, outside) in [
        ((b.x, mid_y), (b.x - 1, mid_y)),
        ((b.x + b.width - 1, mid_y), (b.x + b.width, mid_y)),
        ((mid_x, b.y), (mid_x, b.y - 1)),
        ((mid_x, b.y + b.height - 1), (mid_x, b.y + b.height)),
    ] {
        assert_eq!(at(inside.0, inside.1), accent, "{inside:?} is the button");
        assert_ne!(at(outside.0, outside.1), accent, "{outside:?} is not");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tables_tabs_code_and_icons_export_their_text_and_marks() {
    let mut spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let body = serde_json::from_value(serde_json::json!([
        {"component": "table", "children": [
            {"component": "row", "props": {"header": true}, "children": [{"component": "cell", "text": "Name"}]},
            {"component": "row", "children": [{"component": "cell", "text": "sample"}]},
        ]},
        {"component": "tabs", "children": [
            {"component": "tab", "text": "Open", "props": {"active": true}},
            {"component": "tab", "text": "Closed"},
        ]},
        {"component": "code", "text": "cargo  test"},
        {"component": "icon", "props": {"icon": "check"}},
        {"component": "icon", "props": {"icon": "trash", "label": "Delete"}},
    ]))
    .unwrap();
    let title = "Kit".to_owned();
    spec.screens.insert("kit".into(), Screen { title, body });
    assert_eq!(validate(&spec), vec![]);
    let cell = Cell {
        target: Target::Screen("kit".to_owned()),
        ..home("desktop", "light")
    };
    let browser = browser().await;
    let tree = browser.export(&spec, &cell, None).await.unwrap().tree;
    browser.close().await;
    assert_eq!(
        tree.text(Level::L1),
        "screens/kit/desktop/light\ntable\n  row\n    cell header \"Name\"\n  row\n    cell \"sample\"\n\
         tabs flex=row\n  tab active \"Open\"\n  tab \"Closed\"\ncode \"cargo test\"\n\
         icon icon=check\nicon icon=trash \"Delete\"\nstyles:\nicon: flex=row\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn checked_controls_look_checked_and_a_modal_sits_over_its_scrim() {
    let mut spec = load(&manifest("../../fixtures/application/minimal")).unwrap();
    let body = serde_json::from_value(serde_json::json!([
        {"component": "checkbox", "id": "on", "text": "Ship", "props": {"checked": true}},
        {"component": "checkbox", "id": "off", "text": "Ship"},
        {"component": "switch", "id": "lit", "text": "Dark", "props": {"checked": true}},
        {"component": "switch", "id": "unlit", "text": "Dark"},
        {"component": "switch", "text": "Dark", "props": {"disabled": true}},
        {"component": "select", "text": "Open", "props": {"label": "State", "error": true}},
        {"component": "textarea", "text": "Notes"},
        {"component": "modal", "id": "dialog", "props": {"background": "{color.bg}", "padding": "{space.4}"},
         "children": [{"component": "text", "text": "Sure?"}]},
    ]))
    .unwrap();
    let title = "Form".to_owned();
    spec.screens.insert("form".into(), Screen { title, body });
    assert_eq!(validate(&spec), vec![]);
    let cell = Cell {
        target: Target::Screen("form".to_owned()),
        ..home("desktop", "light")
    };
    let browser = browser().await;
    let tree = browser.export(&spec, &cell, None).await.unwrap().tree;
    let shot = browser.render(&spec, &cell).await.unwrap();
    let mut crops = Vec::new();
    for id in ["on", "off", "lit", "unlit"] {
        crops.push(
            browser
                .export(&spec, &cell, Some(id))
                .await
                .unwrap()
                .crop
                .unwrap(),
        );
    }
    browser.close().await;

    assert_eq!(
        tree.text(Level::L1),
        "screens/form/desktop/light\ncheckbox#on checked \"Ship\"\ncheckbox#off \"Ship\"\n\
         switch#lit checked \"Dark\"\nswitch#unlit \"Dark\"\nswitch disabled \"Dark\"\nselect error \"Open\"\n\
         textarea \"Notes\"\nmodal#dialog flex=column background={color.bg} padding={space.4}\n\
         \x20 text \"Sure?\"\nstyles:\ncheckbox: flex=row align=center\nswitch: flex=row align=center\n"
    );
    assert_ne!(
        decode(&crops[0]),
        decode(&crops[1]),
        "checked and unchecked checkboxes differ"
    );
    assert_ne!(
        decode(&crops[2]),
        decode(&crops[3]),
        "on and off switches differ"
    );

    let b = tree.find("dialog").unwrap().bounds;
    let (width, _, page) = decode(&shot.png);
    let at = |x: i64, y: i64| page[(y * i64::from(width) + x) as usize];
    assert_eq!(
        at(b.x + 2, b.y + 2),
        [0xff, 0xff, 0xff, 0xff],
        "the panel is not dimmed"
    );
    assert!(at(0, 0)[0] < 0xc0, "the page is under the scrim");
    let sure = tree.find("dialog").unwrap().children[0].bounds;
    let ink = (sure.x..sure.x + sure.width)
        .flat_map(|x| (sure.y..sure.y + sure.height).map(move |y| (x, y)))
        .any(|(x, y)| at(x, y)[0] < 0x40);
    assert!(ink, "the modal's text is drawn over the scrim");
}

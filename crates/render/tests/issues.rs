use std::fs;
use std::path::{Path, PathBuf};

use renderwright_render::{Axis, Browser, Cell, Issue, Level, Target, Tree, matrix};
use renderwright_spec::{load, read, save};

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

fn home(breakpoint: &str) -> Cell {
    Cell {
        target: Target::Screen("home".to_owned()),
        breakpoint: breakpoint.to_owned(),
        theme: "dark".to_owned(),
    }
}

/// The tree of `cell` in examples/minimal with each `(file, from, to)` edit applied.
async fn export(browser: &Browser, edits: &[(&str, &str, &str)], cell: &Cell) -> Tree {
    let dir = tempfile::tempdir().unwrap();
    save(
        &read(&manifest("../../examples/minimal")).unwrap(),
        dir.path(),
    )
    .unwrap();
    for (file, from, to) in edits {
        let path = dir.path().join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "`{from}` in {file}");
        fs::write(&path, text.replacen(from, to, 1)).unwrap();
    }
    let spec = load(dir.path()).unwrap();
    browser.export(&spec, cell, None).await.unwrap().tree
}

fn lines(tree: &Tree) -> Vec<String> {
    tree.issues()
        .into_iter()
        .map(|(node, issue)| format!("{}: {issue}", node.label()))
        .collect()
}

const INK: &str = "\"$value\": \"#f4f4f2\"";

#[tokio::test(flavor = "multi_thread")]
async fn the_example_has_no_issues_in_any_cell() {
    let spec = load(&manifest("../../examples/minimal")).unwrap();
    let browser = browser().await;
    for cell in matrix(&spec) {
        let tree = browser.export(&spec, &cell, None).await.unwrap().tree;
        assert_eq!(lines(&tree), Vec::<String>::new(), "{cell}");
    }
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn contrast() {
    let browser = browser().await;
    let tokens = "tokens/dark.tokens.json";
    let low = (tokens, INK, "\"$value\": \"#6d6d6d\"");
    let tree = export(&browser, &[low], &home("desktop")).await;
    assert_eq!(lines(&tree), ["heading: contrast 3.9:1 < 4.5"]);
    assert!(
        tree.text(Level::L0)
            .ends_with("\nissues:\nheading: contrast 3.9:1 < 4.5\n")
    );

    let large = [
        low,
        (
            tokens,
            "\"value\": 16,\n          \"unit\": \"px\"\n        },\n        \"fontWeight\"",
            "\"value\": 24,\n          \"unit\": \"px\"\n        },\n        \"fontWeight\"",
        ),
        (
            "components/card.yaml",
            "color: '{color.ink}'",
            "color: '{color.ink}'\n  typography: '{type.body}'",
        ),
    ];
    let tree = export(&browser, &large, &home("desktop")).await;
    assert_eq!(
        lines(&tree),
        Vec::<String>::new(),
        "3.9:1 passes as large text"
    );

    let translucent = [(
        tokens,
        "\"$value\": \"#050506\"",
        "\"$value\": \"#05050680\"",
    )];
    let tree = export(&browser, &translucent, &home("desktop")).await;
    assert_eq!(
        lines(&tree),
        [
            "heading: contrast 3.4:1 < 4.5",
            "button#cta: contrast 3.4:1 < 4.5"
        ],
        "a half-transparent colour is composited over what lies beneath it"
    );

    let button = Cell {
        target: Target::Component {
            name: "button".to_owned(),
            variant: Some("secondary".to_owned()),
            state: Some("default".to_owned()),
        },
        breakpoint: "desktop".to_owned(),
        theme: "dark".to_owned(),
    };
    let tree = export(&browser, &[low], &button).await;
    assert_eq!(lines(&tree), ["button: contrast 3.9:1 < 4.5"]);
    let button = Cell {
        target: Target::Component {
            name: "button".to_owned(),
            variant: Some("secondary".to_owned()),
            state: Some("disabled".to_owned()),
        },
        ..button
    };
    let tree = export(&browser, &[low], &button).await;
    assert_eq!(
        lines(&tree),
        Vec::<String>::new(),
        "inactive components are exempt"
    );

    let faded = [(
        "screens/home.yaml",
        "level: 1",
        "level: 1\n      opacity: '{opacity.disabled}'",
    )];
    let light = Cell {
        theme: "light".to_owned(),
        ..home("desktop")
    };
    let tree = export(&browser, &faded, &light).await;
    assert_eq!(
        lines(&tree),
        ["heading: contrast 3.5:1 < 4.5"],
        "half-opaque ink blends with the card beneath it"
    );
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn overflow() {
    let browser = browser().await;
    let word = "Pneumonoultramicroscopicsilicovolcanoconiosis";
    let heading = "text: Minimal example";
    let tree = export(
        &browser,
        &[("screens/home.yaml", heading, &format!("text: {word}"))],
        &home("mobile"),
    )
    .await;
    let issues = tree.issues();
    assert_eq!(
        issues.len(),
        1,
        "only the heading, not the card around it: {:?}",
        lines(&tree)
    );
    let (node, issue) = issues[0];
    assert_eq!(node.component, "heading");
    assert!(
        matches!(issue, Issue::Overflow { axis: Axis::X, content, room: 358 } if *content > 358),
        "{issue}"
    );

    let both = lines(&pulled(&browser, -20, &format!("text: {word}"), "mobile").await);
    for spill in ["heading: overflow x ", "card#hero: overflow x "] {
        assert!(
            both.iter().any(|l| l.starts_with(spill)),
            "the card still reports the button pulled out of it: {both:?}"
        );
    }

    let words =
        "text: Pneumono ultra microscopic silico volcano coniosis, and then some more words";
    let tree = export(
        &browser,
        &[("screens/home.yaml", heading, words)],
        &home("mobile"),
    )
    .await;
    assert_eq!(
        lines(&tree),
        Vec::<String>::new(),
        "wrapping text does not overflow"
    );
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn clipping() {
    let browser = browser().await;
    let input = |value: &str| {
        format!("href: /start\n  - id: email\n    component: input\n    text: {value}")
    };
    let long = input("someone.with.a.very.long.address@a-long-domain-name.example.com");
    let tree = export(
        &browser,
        &[("screens/home.yaml", "href: /start", &long)],
        &home("mobile"),
    )
    .await;
    let issues = tree.issues();
    assert_eq!(issues.len(), 1, "{:?}", lines(&tree));
    let (node, issue) = issues[0];
    assert_eq!(node.label(), "input#email");
    assert!(
        matches!(issue, Issue::Clipped { axis: Axis::X, content, room } if content > room),
        "{issue}"
    );
    assert!(lines(&tree)[0].starts_with("input#email: clipped x "));

    let short = input("a@b.co");
    let tree = export(
        &browser,
        &[("screens/home.yaml", "href: /start", &short)],
        &home("mobile"),
    )
    .await;
    assert_eq!(
        lines(&tree),
        Vec::<String>::new(),
        "a value that fits is not clipped"
    );
    browser.close().await;
}

/// The home screen with the button pulled `px` towards its neighbours by a margin, under `heading`.
async fn pulled(browser: &Browser, px: i64, heading: &str, breakpoint: &str) -> Tree {
    let space = "\"space\": {\n    \"$type\": \"dimension\",";
    let token = format!(
        "{space}\n    \"neg\": {{\n      \"$value\": {{\n        \"value\": {px},\n        \"unit\": \"px\"\n      }}\n    }},"
    );
    let edits = [
        ("tokens/dark.tokens.json", space, token.as_str()),
        ("tokens/light.tokens.json", space, &token),
        (
            "screens/home.yaml",
            "href: /start",
            "href: /start\n      margin: '{space.neg}'",
        ),
        ("screens/home.yaml", "text: Minimal example", heading),
    ];
    export(browser, &edits, &home(breakpoint)).await
}

#[tokio::test(flavor = "multi_thread")]
async fn overlap() {
    let browser = browser().await;
    let found = lines(&pulled(&browser, -20, "text: Minimal example", "desktop").await);
    assert!(
        found.contains(&"button#cta: overlaps heading 1248x4".to_owned()),
        "a 20px pull across a 16px gap overlaps by 4px: {found:?}"
    );
    assert_eq!(
        lines(&pulled(&browser, -16, "text: Minimal example", "desktop").await),
        Vec::<String>::new(),
        "boxes that only touch do not overlap"
    );
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn responsive_fluid_type_and_icons_render_with_no_issues_across_breakpoints() {
    let browser = browser().await;
    let word = "Antidisestablishmentarianism";
    let heading = "text: Minimal example";

    let big_word = format!("text: {word}");
    let plain = [
        (
            "screens/home.yaml",
            "level: 1",
            "level: 1\n      typography: '{type.display}'",
        ),
        ("screens/home.yaml", heading, big_word.as_str()),
    ];
    let tree = export(&browser, &plain, &home("mobile")).await;
    assert!(
        !tree.issues().is_empty(),
        "a fixed display-size heading overflows a mobile card without fluid scaling: {:?}",
        lines(&tree)
    );

    let fluid = [
        (
            "components/card.yaml",
            "radius: '{radius.md}'",
            "radius: '{radius.md}'\n  container: true",
        ),
        (
            "screens/home.yaml",
            "level: 1",
            "level: 1\n      fluid: '{type.display}'",
        ),
        ("screens/home.yaml", heading, big_word.as_str()),
        (
            "screens/home.yaml",
            "href: /start",
            "href: /start\n  - id: mark\n    component: icon\n    props:\n      name: arrow-right",
        ),
    ];
    for breakpoint in ["mobile", "tablet", "desktop"] {
        for theme in ["dark", "light"] {
            let cell = Cell {
                theme: theme.to_owned(),
                ..home(breakpoint)
            };
            let tree = export(&browser, &fluid, &cell).await;
            assert_eq!(
                lines(&tree),
                Vec::<String>::new(),
                "{cell}: fluid type and the icon slot should leave no issues"
            );
        }
    }
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn fluid_type_reaches_close_to_its_token_size_in_a_wide_container() {
    let browser = browser().await;
    let edits = [
        (
            "components/card.yaml",
            "radius: '{radius.md}'",
            "radius: '{radius.md}'\n  container: true",
        ),
        (
            "screens/home.yaml",
            "component: heading",
            "id: fluid-heading\n    component: heading",
        ),
        (
            "screens/home.yaml",
            "level: 1",
            "level: 1\n      fluid: '{type.display}'",
        ),
    ];
    let tree = export(&browser, &edits, &home("desktop")).await;
    let heading = tree.find("fluid-heading").expect("no #fluid-heading node");
    let token_size = 48.0;
    assert!(
        heading.font_size >= token_size * 0.85,
        "a fluid heading should reach close to its {token_size}px token size in a desktop-wide \
         container, got {}px",
        heading.font_size
    );
    browser.close().await;
}


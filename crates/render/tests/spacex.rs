use std::fs;
use std::path::{Path, PathBuf};

use renderwright_render::{Browser, Cell, Level, Target, Tree, TreeNode, matrix};
use renderwright_spec::{Node, Scalar, Spec, load, read, save};

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The committed value of `tokens/dark.tokens.json`'s `{group}.{key}.$value`, as a `"..."` JSON literal.
fn token_value(group: &str, key: &str) -> String {
    let json = fs::read_to_string(manifest("../../examples/spacex/tokens/dark.tokens.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    serde_json::to_string(&parsed[group][key]["$value"]).unwrap()
}

/// The same value with its surrounding quotes stripped, for substring edits that are not JSON-aware.
fn token_hex(group: &str, key: &str) -> String {
    token_value(group, key).trim_matches('"').to_owned()
}

fn spacex() -> Spec {
    load(&manifest("../../examples/spacex")).unwrap_or_else(|e| panic!("{e}"))
}

async fn browser() -> Browser {
    let chrome = std::process::Command::new(manifest("../../tools/chromium.sh"))
        .output()
        .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    let chrome = String::from_utf8(chrome.stdout).unwrap();
    Browser::launch(chrome.trim()).await.unwrap()
}

fn cell(target: Target, breakpoint: &str) -> Cell {
    Cell {
        target,
        breakpoint: breakpoint.to_owned(),
        theme: "dark".to_owned(),
    }
}

fn home(breakpoint: &str) -> Cell {
    cell(Target::Screen("home".to_owned()), breakpoint)
}

fn lines(tree: &Tree) -> Vec<String> {
    tree.issues()
        .into_iter()
        .map(|(node, issue)| format!("{}: {issue}", node.label()))
        .collect()
}

/// examples/spacex with each `(file, from, to)` edit applied.
fn edited(edits: &[(&str, &str, &str)]) -> Spec {
    let dir = tempfile::tempdir().unwrap();
    save(
        &read(&manifest("../../examples/spacex")).unwrap(),
        dir.path(),
    )
    .unwrap();
    for (file, from, to) in edits {
        let path = dir.path().join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "`{from}` in {file}");
        fs::write(&path, text.replacen(from, to, 1)).unwrap();
    }
    load(dir.path()).unwrap_or_else(|e| panic!("{e}"))
}

async fn tree(browser: &Browser, spec: &Spec, cell: &Cell) -> Tree {
    browser.export(spec, cell, None).await.unwrap().tree
}

fn nodes(nodes: &[Node]) -> Vec<&Node> {
    nodes
        .iter()
        .flat_map(|n| std::iter::once(n).chain(self::nodes(&n.children)))
        .collect()
}

fn inside(inner: &TreeNode, outer: &TreeNode) -> bool {
    let (a, b) = (inner.bounds, outer.bounds);
    a.x >= b.x && a.y >= b.y && a.x + a.width <= b.x + b.width && a.y + a.height <= b.y + b.height
}

#[tokio::test(flavor = "multi_thread")]
async fn every_cell_renders_without_issues() {
    let spec = spacex();
    let browser = browser().await;
    let mut failed = Vec::new();
    for cell in matrix(&spec) {
        let tree = tree(&browser, &spec, &cell).await;
        if !lines(&tree).is_empty() {
            failed.push(tree.text(Level::L2));
        }
    }
    browser.close().await;
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn every_section_is_on_the_home_screen() {
    let spec = spacex();
    let home = &spec.screens["home"];
    let ids: Vec<_> = nodes(&home.body)
        .into_iter()
        .filter_map(|n| n.id.as_deref())
        .collect();
    for id in [
        "header",
        "home",
        "stats",
        "product",
        "capabilities",
        "pricing",
        "news",
        "footer",
    ] {
        assert!(ids.contains(&id), "no section #{id}");
    }
    let links: Vec<_> = nodes(&home.body)
        .into_iter()
        .filter(|n| n.component == "nav_link")
        .filter_map(|n| match n.props.get("href") {
            Some(Scalar::Str(href)) => href.strip_prefix('#'),
            _ => None,
        })
        .collect();
    for link in links {
        assert!(ids.contains(&link), "#{link} goes nowhere");
    }
}

#[test]
fn calls_to_action_are_consistent() {
    let spec = spacex();
    let all = nodes(&spec.screens["home"].body);
    let buttons: Vec<_> = all.iter().filter(|n| n.component == "button").collect();
    for a in &buttons {
        for b in &buttons {
            if a.text == b.text {
                assert_eq!(a.props.get("href"), b.props.get("href"), "{:?}", a.text);
            }
        }
    }
    for tier in all.iter().filter(|n| n.component == "tier") {
        let variants: Vec<_> = nodes(&tier.children)
            .into_iter()
            .filter(|n| n.component == "button")
            .map(|n| n.variant.as_deref().unwrap())
            .collect();
        let want = match tier.variant.as_deref() {
            Some("highlighted") => "primary",
            _ => "secondary",
        };
        assert_eq!(variants, [want], "{:?}", tier.id);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_h1_and_primary_cta_sit_over_the_poster() {
    let spec = spacex();
    let browser = browser().await;
    for breakpoint in ["desktop", "mobile"] {
        let tree = tree(&browser, &spec, &home(breakpoint)).await;
        let poster = tree.find("home").unwrap();
        assert_eq!(poster.primitive, "media");
        for id in ["hero-title", "hero-cta"] {
            let node = tree.find(id).unwrap();
            assert!(
                inside(node, poster),
                "{breakpoint}: #{id} is not over the poster"
            );
        }
        assert_eq!(
            tree.find("hero-cta").unwrap().variant.as_deref(),
            Some("primary")
        );
        assert_eq!(tree.find("hero-title").unwrap().primitive, "heading");
    }
    let doc = renderwright_render::html(&spec, &home("desktop")).unwrap();
    assert_eq!(doc.matches("<h1 ").count(), 1);
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn text_over_the_poster_is_scored_against_its_scrim_over_every_grey() {
    let browser = browser().await;
    let shade_pattern = format!("\"$value\": {}", token_value("color", "shade"));
    let no_panel = (
        "components/hero_copy.yaml".to_owned(),
        "  background: '{color.panel}'\n".to_owned(),
        String::new(),
    );
    let scrim = |hex: &str| ("tokens/dark.tokens.json".to_owned(), shade_pattern.clone(), hex.to_owned());
    let scored = async |edits: &[(String, String, String)]| {
        let edits: Vec<(&str, &str, &str)> = edits
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect();
        lines(&tree(&browser, &edited(&edits), &home("desktop")).await)
    };
    assert_eq!(scored(&[]).await, Vec::<String>::new());
    assert_eq!(
        scored(&[no_panel.clone(), scrim("\"$value\": \"#000000e6\"")]).await,
        Vec::<String>::new(),
        "an 0.8 scrim keeps small dim text readable over any poster pixel"
    );
    assert_eq!(
        scored(&[no_panel.clone(), scrim("\"$value\": \"#00000099\"")]).await,
        [
            "eyebrow: contrast 2.1:1 < 4.5",
            "lead: contrast 2.1:1 < 4.5",
            "button: contrast 2.1:1 < 4.5",
        ],
        "an 0.6 scrim fails dim text over a bright poster; the h1 still passes"
    );
    let ink_dim = token_hex("color", "ink-dim");
    let grey = scored(&[
        no_panel.clone(),
        scrim("\"$value\": \"#00000000\""),
        ("tokens/dark.tokens.json".to_owned(), ink_dim, "#767676".to_owned()),
    ])
    .await;
    assert!(
        grey.contains(&"lead: contrast 1.0:1 < 4.5".to_owned()),
        "mid-grey text clears 4.5 against both white and black yet matches a grey poster pixel: {grey:?}"
    );
    let bare = [
        no_panel.clone(),
        (
            "components/hero_media.yaml".to_owned(),
            "  scrim: '{color.shade}'\n".to_owned(),
            String::new(),
        ),
    ];
    let bare = scored(&bare).await;
    assert!(
        bare.contains(&"title#hero-title: contrast 1.0:1 < 3".to_owned()),
        "ink straight on the poster matches some poster pixel: {bare:?}"
    );
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn siblings_pulled_together_still_overlap() {
    let browser = browser().await;
    let spec = edited(&[
        (
            "components/stats.yaml",
            "    text: to low orbit\n",
            "    text: to low orbit\n    props:\n      margin: '{space-neg}'\n",
        ),
        (
            "tokens/dark.tokens.json",
            "  \"radius\": {",
            "  \"space-neg\": {\"$type\": \"dimension\", \"$value\": {\"value\": -40, \"unit\": \"px\"}},\n  \"radius\": {",
        ),
    ]);
    let found = lines(&tree(&browser, &spec, &home("desktop")).await);
    assert!(found.iter().any(|l| l.contains(": overlaps ")), "{found:?}");
    browser.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_surface_is_behind_every_component() {
    let browser = browser().await;
    let ghost = cell(
        Target::Component {
            name: "button".to_owned(),
            variant: Some("ghost".to_owned()),
            state: Some("default".to_owned()),
        },
        "desktop",
    );
    let with = spacex();
    assert_eq!(
        lines(&tree(&browser, &with, &ghost).await),
        Vec::<String>::new()
    );
    let without = edited(&[("spec.yaml", "page: page\n", "")]);
    assert_eq!(
        lines(&tree(&browser, &without, &ghost).await),
        ["button: contrast 2.6:1 < 4.5"],
        "without a page surface the ghost button's dim ink sits on white"
    );
    browser.close().await;
}

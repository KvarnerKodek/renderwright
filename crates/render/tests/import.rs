use std::path::Path;

use renderwright_render::{Browser, Capture, Cell, Target, capture, cluster, draft};
use renderwright_spec::{Breakpoint, Node, Spec, load, save, validate};
use serde_json::{Value, json};

const DESKTOP: Breakpoint = Breakpoint {
    width: 1280,
    height: 800,
};

fn chrome() -> String {
    let chrome = std::process::Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/chromium.sh"),
    )
    .output()
    .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    String::from_utf8(chrome.stdout).unwrap().trim().to_owned()
}

fn text(content: &str, size: &str, weight: &str, line: &str, color: &str) -> Value {
    json!({
        "tag": "#text", "text": content,
        "style": {
            "color": color, "font-family": "Inter", "font-size": size,
            "font-weight": weight, "line-height": line,
        },
    })
}

fn worked_example() -> Capture {
    let cta = |label: &str, href: &str| {
        json!({
            "tag": "a", "text": label, "attrs": {"href": href},
            "style": {
                "display": "inline", "color": "rgb(255, 255, 255)",
                "background-color": "rgb(11, 122, 94)",
                "padding-top": "8px", "padding-right": "16px",
                "padding-bottom": "8px", "padding-left": "16px",
                "border-top-left-radius": "6px",
                "font-family": "Inter", "font-size": "16px", "font-weight": "400",
                "line-height": "24px",
            },
        })
    };
    let mut heading = text("Hello", "32px", "700", "40px", "rgb(17, 17, 19)");
    heading["tag"] = "h1".into();
    let mut body = text("Body", "16px", "400", "24px", "rgb(17, 17, 19)");
    body["tag"] = "p".into();
    serde_json::from_value(json!({
        "title": "Home",
        "body": {
            "tag": "body",
            "style": {
                "background-color": "rgb(255, 255, 255)",
                "font-family": "Inter",
            },
            "children": [heading, cta("Buy", "/a"), cta("Sell", "/b"), body],
        },
    }))
    .unwrap()
}

/// Every node of `clustered` renders the props its counterpart in `flat` was drafted with.
fn assert_same_props(clustered: &Spec, a: &[Node], flat: &Spec, b: &[Node]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert_eq!(clustered.props(a), flat.props(b), "{a:?}");
        assert_eq!(a.text, b.text);
        let primitive = |spec: &Spec, n: &Node| {
            spec.components
                .get(&n.component)
                .map_or(n.component.clone(), |c| c.primitive.clone())
        };
        assert_eq!(primitive(clustered, a), primitive(flat, b));
        assert_same_props(clustered, &a.children, flat, &b.children);
    }
}

#[test]
fn worked_example_drafts_value_named_tokens_and_signature_components() {
    let capture = worked_example();
    let flat = draft(&capture, "example", "home", "desktop", DESKTOP);
    let spec = cluster(flat.clone());
    let dir = tempfile::tempdir().unwrap();
    save(&spec, dir.path()).unwrap();
    let loaded = load(dir.path()).unwrap_or_else(|e| panic!("{e}"));
    assert!(validate(&loaded).is_empty());
    assert_eq!(loaded, spec);

    let px = |v: u32| json!({"value": v, "unit": "px"});
    let theme = serde_json::to_value(&spec.themes["light"]).unwrap();
    assert_eq!(
        theme,
        json!({
            "color": {
                "$type": "color",
                "0b7a5e": {"$value": "#0b7a5e"},
                "111113": {"$value": "#111113"},
                "ffffff": {"$value": "#ffffff"},
            },
            "space": {"$type": "dimension", "16": {"$value": px(16)}},
            "radius": {"$type": "dimension", "6": {"$value": px(6)}},
            "type": {
                "$type": "typography",
                "16-400": {"$value": {
                    "fontFamily": "Inter", "fontSize": px(16), "fontWeight": 400,
                    "lineHeight": 1.5,
                }},
                "32-700": {"$value": {
                    "fontFamily": "Inter", "fontSize": px(32), "fontWeight": 700,
                    "lineHeight": 1.25,
                }},
            },
        })
    );
    let keys = |group: &str| -> Vec<String> {
        theme[group].as_object().unwrap().keys().cloned().collect()
    };
    assert_eq!(keys("color"), ["$type", "0b7a5e", "111113", "ffffff"]);
    assert_eq!(keys("type"), ["$type", "16-400", "32-700"]);

    assert_eq!(spec.name, "example");
    assert_eq!(spec.themes.keys().collect::<Vec<_>>(), ["light"]);
    assert_eq!(spec.page.as_deref(), Some("page"));
    assert_eq!(
        spec.breakpoints.iter().collect::<Vec<_>>(),
        [(&"desktop".to_owned(), &DESKTOP)]
    );
    assert_eq!(
        spec.components.keys().collect::<Vec<_>>(),
        ["page", "button-1"]
    );
    assert_eq!(
        serde_json::to_value(&spec.components["page"]).unwrap(),
        json!({"primitive": "stack", "props": {"background": "{color.ffffff}"}})
    );
    assert_eq!(
        serde_json::to_value(&spec.components["button-1"]).unwrap(),
        json!({"primitive": "button", "props": {
            "background": "{color.0b7a5e}", "color": "{color.ffffff}",
            "padding": "{space.16}", "radius": "{radius.6}", "typography": "{type.16-400}",
        }})
    );
    let screen = &spec.screens["home"];
    assert_eq!(screen.title, "Home");
    assert_eq!(
        serde_json::to_value(&screen.body).unwrap(),
        json!([
            {"component": "heading", "text": "Hello", "props": {
                "level": 1, "color": "{color.111113}", "typography": "{type.32-700}",
            }},
            {"component": "button-1", "text": "Buy", "props": {"href": "/a"}},
            {"component": "button-1", "text": "Sell", "props": {"href": "/b"}},
            {"component": "text", "text": "Body", "props": {
                "color": "{color.111113}", "typography": "{type.16-400}",
            }},
        ])
    );
    let mut third: Vec<_> = spec.props(&screen.body[2]).into_keys().collect();
    third.sort();
    assert_eq!(
        third,
        [
            "background",
            "color",
            "href",
            "padding",
            "radius",
            "typography"
        ]
    );
    assert_same_props(&spec, &screen.body, &flat, &flat.screens["home"].body);
}

#[test]
fn type_tokens_differing_in_family_or_line_height_take_a_suffix_in_document_order() {
    let mut capture = worked_example();
    let children = &mut capture.body.children;
    children[3]
        .style
        .insert("line-height".into(), "normal".into());
    children[1]
        .style
        .insert("font-family".into(), "\"Open Sans\", sans-serif".into());
    let spec = draft(&capture, "example", "home", "desktop", DESKTOP);
    let theme = serde_json::to_value(&spec.themes["light"]).unwrap();
    let types = theme["type"].as_object().unwrap();
    assert_eq!(
        types.keys().collect::<Vec<_>>(),
        ["$type", "16-400", "16-400-2", "16-400-3", "32-700"]
    );
    assert_eq!(
        types["16-400"]["$value"]["fontFamily"],
        json!(["Open Sans", "sans-serif"])
    );
    assert_eq!(types["16-400-2"]["$value"]["fontFamily"], json!("Inter"));
    assert_eq!(types["16-400-3"]["$value"]["lineHeight"], json!(1.2));
    assert!(validate(&spec).is_empty(), "{:?}", validate(&spec));
}

#[tokio::test(flavor = "multi_thread")]
async fn imports_fixture_page_into_spec() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/import.html");
    let url = format!("file://{}", page.canonicalize().unwrap().display());
    let capture = capture(chrome(), &url, DESKTOP.width, DESKTOP.height)
        .await
        .unwrap();
    let flat = draft(&capture, "fixture", "home", "desktop", DESKTOP);
    let spec = cluster(flat.clone());
    let dir = tempfile::tempdir().unwrap();
    save(&spec, dir.path()).unwrap();
    let loaded = load(dir.path()).unwrap_or_else(|e| panic!("{e}"));
    assert!(validate(&loaded).is_empty());

    let screen = &loaded.screens["home"];
    assert_eq!(screen.title, "Fixture home");
    let body = serde_json::to_value(&screen.body).unwrap();
    let components: Vec<_> = loaded.components.keys().map(String::as_str).collect();
    assert_eq!(
        components,
        [
            "page",
            "link-1",
            "text-1",
            "button-1",
            "stack-1",
            "heading-1"
        ],
        "{body:#}"
    );
    assert_eq!(body.as_array().unwrap().len(), 3, "{body:#}");
    assert_eq!(
        body[0],
        json!({"component": "nav", "props": {
            "padding": "{space.16}", "align": "center", "justify": "between",
        }, "children": [
            {"component": "link-1", "text": "Home", "props": {"href": "/"}},
            {"component": "link-1", "text": "About", "props": {"href": "/about"}},
        ]})
    );
    assert_eq!(
        body[1],
        json!({"component": "stack", "children": [
            {"component": "heading", "text": "Hello", "props": {
                "level": 1, "color": "{color.111113}", "typography": "{type.32-700}",
            }},
            {"component": "text-1", "text": "Body copy with bold words."},
            {"component": "button-1", "text": "Buy", "props": {"href": "/a"}},
            {"component": "button-1", "text": "Sell", "props": {"href": "/b"}},
            {"component": "media", "props": {"src": "hero.png", "alt": "Hero"}},
        ]})
    );
    let card = |title: &str, line: &str| {
        json!({"component": "stack-1", "children": [
            {"component": "heading-1", "text": title},
            {"component": "text-1", "text": line},
        ]})
    };
    assert_eq!(
        body[2],
        json!({"component": "grid", "props": {
            "padding": "{space.16}", "gap": "{space.16}", "columns": 3,
        }, "children": [card("One", "First"), card("Two", "Second"), card("Three", "Third")]})
    );
    assert_eq!(
        serde_json::to_value(&loaded.components["stack-1"]).unwrap(),
        json!({"primitive": "stack", "props": {
            "background": "{color.f4f4f5}", "padding": "{space.16}", "radius": "{radius.6}",
            "gap": "{space.8}",
        }})
    );
    assert_eq!(
        serde_json::to_value(&loaded.components["heading-1"]).unwrap(),
        json!({"primitive": "heading", "props": {
            "level": 2, "color": "{color.111113}", "typography": "{type.20-600}",
        }})
    );
    assert_eq!(
        serde_json::to_value(&loaded.themes["light"]).unwrap()["type"]["16-400"]["$value"],
        json!({
            "fontFamily": ["Inter", "sans-serif"], "fontSize": {"value": 16, "unit": "px"},
            "fontWeight": 400, "lineHeight": 1.5,
        })
    );
    assert_same_props(&loaded, &screen.body, &flat, &flat.screens["home"].body);

    let cell = Cell {
        target: Target::Screen("home".to_owned()),
        breakpoint: "desktop".to_owned(),
        theme: "light".to_owned(),
    };
    let browser = Browser::launch(chrome()).await.unwrap();
    let shot = browser.render(&loaded, &cell).await;
    browser.close().await;
    assert!(!shot.unwrap().png.is_empty(), "the drafted screen renders");
}

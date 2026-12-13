use std::path::Path;

use renderwright_render::{Cell, Target, html};
use renderwright_spec::{Node, Props, Scalar, load};

#[test]
fn html_strips_javascript_href_and_remote_media_src() {
    let mut spec =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal"))
            .unwrap();
    let body = &mut spec.screens.get_mut("home").unwrap().body;
    body.push(Node {
        id: None,
        component: "link".into(),
        variant: None,
        state: None,
        text: Some("click".into()),
        select: None,
        props: Props::from([("href".into(), Scalar::Str("javascript:alert(1)".into()))]),
        at: Default::default(),
        children: vec![],
    });
    body.push(Node {
        id: None,
        component: "media".into(),
        variant: None,
        state: None,
        text: None,
        select: None,
        props: Props::from([
            (
                "src".into(),
                Scalar::Str("https://evil.example/pixel.png".into()),
            ),
            ("alt".into(), Scalar::Str("tracker".into())),
        ]),
        at: Default::default(),
        children: vec![],
    });
    let doc = html(
        &spec,
        &Cell {
            target: Target::Screen("home".into()),
            breakpoint: "desktop".into(),
            theme: "light".into(),
        },
    )
    .unwrap();
    assert!(!doc.contains("javascript:alert"), "{doc}");
    assert!(!doc.contains("evil.example"), "{doc}");
}

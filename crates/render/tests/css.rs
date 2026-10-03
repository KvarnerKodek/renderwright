use renderwright_render::{Cell, Target, html};
use renderwright_spec::{Breakpoint, Node, Screen, Spec, TokenGroup, validate};

const THEME: &str = r##"{
  "fill": {
    "$type": "gradient",
    "$value": {
      "type": "radial",
      "stops": [{ "color": "#000", "position": 0 }, { "color": "#fff", "position": 1 }]
    }
  }
}"##;

fn spec(css: Option<&str>) -> Spec {
    let theme: TokenGroup = serde_json::from_str(THEME).unwrap();
    let node = Node {
        id: None,
        component: "stack".into(),
        variant: None,
        state: None,
        text: None,
        props: Default::default(),
        css: css.map(str::to_owned),
        children: Vec::new(),
    };
    Spec {
        name: "css-gaps".into(),
        breakpoints: [(
            "desktop".to_owned(),
            Breakpoint {
                width: 1200,
                height: 800,
            },
        )]
        .into_iter()
        .collect(),
        themes: [("only".to_owned(), theme)].into_iter().collect(),
        page: None,
        components: Default::default(),
        screens: [(
            "home".to_owned(),
            Screen {
                title: "Home".into(),
                body: vec![node],
            },
        )]
        .into_iter()
        .collect(),
    }
}

fn cell() -> Cell {
    Cell {
        target: Target::Screen("home".into()),
        breakpoint: "desktop".into(),
        theme: "only".into(),
    }
}

#[test]
fn radial_gradient_and_background_image_render() {
    let spec = spec(Some(
        "background-image:url(https://example.com/hero.jpg),radial-gradient(circle,#000,#fff)",
    ));
    assert_eq!(validate(&spec), vec![]);
    let doc = html(&spec, &cell()).unwrap();

    // The theme's radial-gradient token renders in full, not flattened to a solid color.
    assert!(
        doc.contains("radial-gradient(#000 0%,#fff 100%)"),
        "missing radial-gradient var in {doc}"
    );

    // The node's css escape hatch renders its background-image and radial-gradient verbatim.
    assert!(
        doc.contains(
            "style=\"background-image:url(https://example.com/hero.jpg),\
             radial-gradient(circle,#000,#fff)\""
        ),
        "missing escape-hatch style in {doc}"
    );
}

#[test]
fn css_escape_hatch_is_not_rejected_by_validate() {
    let spec = spec(Some("background-image:linear-gradient(red,blue)"));
    assert_eq!(validate(&spec), vec![]);
}

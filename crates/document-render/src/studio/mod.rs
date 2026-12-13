//! An offline catalogue compiled from the same nodes, CSS and assets as normal renders.
use crate::{FONTS, css, html};
use base64::{Engine, engine::general_purpose::STANDARD};
use renderwright_spec::{
    Node, Spec,
    bind::{expand, fixture_scope},
    bundle,
};
use serde_json::{Value, json};

fn fonts() -> String {
    let mut css = crate::browser::PAGE_CSS
        .split("html{")
        .next()
        .unwrap()
        .to_string();
    for (name, data) in FONTS {
        css = css.replace(
            &format!("/v1/fonts/{name}"),
            &format!("data:font/woff2;base64,{}", STANDARD.encode(data)),
        );
    }
    css
}

pub fn catalog(spec: &Spec) -> Value {
    let mut result = bundle(spec);
    let mut rules = String::from(css::BASE);
    for (name, component) in &spec.components {
        html::component_rules(&mut rules, name, component);
    }
    html::responsive_rules(&mut rules, spec);
    if spec.components.values().any(|c| c.primitive == "shell") {
        rules.push_str(css::SHELL_NARROW);
    }
    let mut fragments = json!({});
    for (name, screen) in &spec.screens {
        let nodes = expand(spec, name, &screen.body, &fixture_scope(spec, screen));
        let mut out = String::new();
        for node in nodes {
            html::node_html(&mut out, spec, &node);
        }
        fragments[name] = json!(out);
    }
    let docs = spec
        .fixtures
        .get("fixtures/studio.json")
        .cloned()
        .unwrap_or(json!({}));
    let mut samples = json!({});
    for (name, c) in &spec.components {
        let mut node = Node {
            component: name.clone(),
            ..Node::default()
        };
        if c.children.is_empty()
            && !matches!(c.primitive.as_str(), "figure" | "chart" | "media" | "input")
        {
            node.text = Some(
                docs["components"][name]["example"]
                    .as_str()
                    .unwrap_or(name)
                    .into(),
            );
        }
        let mut out = String::new();
        html::node_html(&mut out, spec, &node);
        samples[name] = json!(out);
    }
    for (key, tokens) in &spec.themes {
        result["styles"][key] = json!(css::theme_rule(tokens));
    }
    result["docs"] = docs;
    result["samples"] = samples;
    result["fragments"] = fragments;
    result["sources"] = json!(spec.themes);
    result["rules"] = json!(rules);
    result["fonts"] = json!(fonts());
    result
}

pub fn studio(spec: &Spec) -> String {
    let data = catalog(spec).to_string().replace('<', "\\u003c");
    format!(
        "{}<style>{}</style><script type=\"application/json\" id=\"data\">{}</script><script>{}\n{}</script></body></html>",
        include_str!("shell.html"),
        include_str!("style.css"),
        data,
        include_str!("model.js"),
        include_str!("app.js")
    )
}

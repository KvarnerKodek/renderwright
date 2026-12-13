use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use crate::model::Spec;

pub const VERSION: u32 = 1;

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// The resolved spec as one JSON document: tokens per theme with aliases replaced, components, screens,
/// fixtures and assets as base64. It is what the Flutter runtime loads.
pub fn bundle(spec: &Spec) -> Value {
    let themes: Map<String, Value> = spec
        .themes
        .iter()
        .map(|(name, theme)| {
            let tokens: Map<String, Value> = theme
                .resolved()
                .into_iter()
                .map(|t| {
                    (
                        t.path,
                        json!({"type": t.kind.to_string(), "value": t.value}),
                    )
                })
                .collect();
            (name.clone(), Value::Object(tokens))
        })
        .collect();
    let assets: Map<String, Value> = spec
        .assets
        .iter()
        .map(|(path, bytes)| {
            (
                path.clone(),
                json!({"type": mime(path), "base64": STANDARD.encode(bytes)}),
            )
        })
        .collect();
    json!({
        "renderwright": VERSION,
        "name": spec.name,
        "breakpoints": spec.breakpoints,
        "page": spec.page,
        "themes": themes,
        "components": spec.components,
        "screens": spec.screens,
        "fixtures": spec.fixtures,
        "strings": spec.strings,
        "assets": assets,
    })
}

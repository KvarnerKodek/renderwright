use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use renderwright_server::{Config, app};
use serde_json::Value;
use tower::ServiceExt;

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Bytes) {
    let request = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, body)
}

async fn post(app: &Router, uri: &str, body: Value) -> (StatusCode, Bytes) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, body)
}

fn server(root: PathBuf) -> Router {
    app(Config {
        root,
        chrome: None,
        viewer: None,
        allow_save: false,
    })
    .unwrap()
}

async fn load(app: &Router, path: &str) -> String {
    let (status, body) = post(app, "/v1/specs", serde_json::json!({ "path": path })).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let json: Value = serde_json::from_slice(&body).unwrap();
    json["id"].as_str().unwrap().to_string()
}

/// A spec with a `base` layer must return every theme already merged with it: a token the
/// theme's own file does not carry (only the base's) must still appear, typed, in the
/// `GET /v1/specs/{id}` response, exactly as `Spec::theme` merges it for render and validate.
#[tokio::test]
async fn themes_in_the_spec_response_carry_their_base_layer() {
    let root = manifest("../../..");
    let app = server(root);
    let id = load(&app, "renderwright/examples/mantine-contract").await;

    let (status, body) = get(&app, &format!("/v1/specs/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    let spec: Value = serde_json::from_slice(&body).unwrap();

    for theme in ["light", "dark"] {
        let group = &spec["themes"][theme];
        // `color` carries `$type` only in base.tokens.json; a theme's own file never repeats it.
        assert_eq!(
            group["color"]["$type"], "color",
            "{theme} theme is missing its base-layered $type on `color`"
        );
        // `accent` is defined only in base.tokens.json.
        assert!(
            group["color"]["accent"]["6"]["$value"].is_string(),
            "{theme} theme is missing the base-only `color.accent` token"
        );
    }
}

/// The real jinni/design checkout also has a base layer; its themes must come back merged too,
/// so the viewer's scope sidebar can build a Tokens group for it.
#[tokio::test]
async fn jinni_design_themes_carry_their_base_layer_and_sheet_types() {
    let root = manifest("../../..");
    if !root.join("jinni/design/spec.yaml").exists() {
        eprintln!("skipping: {} has no jinni/design checkout", root.display());
        return;
    }
    let app = server(root);
    let id = load(&app, "jinni/design").await;

    let (status, body) = get(&app, &format!("/v1/specs/{id}")).await;
    assert_eq!(status, StatusCode::OK);
    let spec: Value = serde_json::from_slice(&body).unwrap();

    for theme in spec["themes"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>()
    {
        let group = &spec["themes"][&theme];
        assert_eq!(
            group["color"]["$type"], "color",
            "{theme} theme of jinni/design is missing its base-layered $type"
        );
    }
}

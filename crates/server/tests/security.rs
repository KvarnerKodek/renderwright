use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use renderwright_server::{Config, app};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

fn minimal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal")
}

fn server() -> (TempDir, Router) {
    let root = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&minimal()).unwrap();
    renderwright_spec::save(&spec, &root.path().join("demo")).unwrap();
    let app = app(Config {
        root: root.path().to_owned(),
        chrome: None,
        viewer: None,
        allow_save: false,
    })
    .unwrap();
    (root, app)
}

#[tokio::test]
async fn patch_exponential_copy_bomb_is_rejected() {
    let (_root, app) = server();
    let create = Request::builder()
        .method(Method::POST)
        .uri("/v1/specs")
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"path": "demo"}).to_string()))
        .unwrap();
    let resp = app.clone().oneshot(create).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let created: Value = serde_json::from_slice(&body).unwrap();
    let id = created["id"].as_str().unwrap();

    let mut ops = vec![json!({"op": "add", "path": "/name", "value": "x".repeat(4096)})];
    for i in 0..30 {
        ops.push(json!({
            "op": "add",
            "path": format!("/screens/home/body/{i}"),
            "value": {"component": "text", "text": "x".repeat(4096)}
        }));
    }
    let mut bomb = vec![json!({
        "op": "add",
        "path": "/screens/home/body/0/children",
        "value": [{"component": "text", "text": "a".repeat(2048), "children": []}]
    })];
    for _ in 0..20 {
        bomb.push(json!({
            "op": "copy",
            "from": "/screens/home/body/0/children",
            "path": "/screens/home/body/0/children/-"
        }));
    }
    let patch = Request::builder()
        .method(Method::PATCH)
        .uri(format!("/v1/specs/{id}"))
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_string(&bomb).unwrap()))
        .unwrap();
    let resp = app.clone().oneshot(patch).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let _ = ops;
}

#[tokio::test]
async fn render_html_sets_sandbox_csp_and_nosniff() {
    let (_root, app) = server();
    let create = Request::builder()
        .method(Method::POST)
        .uri("/v1/specs")
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"path": "demo"}).to_string()))
        .unwrap();
    let resp = app.clone().oneshot(create).await.unwrap();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let id = serde_json::from_slice::<Value>(&body).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let render = Request::builder()
        .method(Method::GET)
        .uri(format!(
            "/v1/specs/{id}/render?screen=home&breakpoint=desktop&theme=light&format=html"
        ))
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(render).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let csp = resp
        .headers()
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(csp.contains("default-src 'none'"), "csp={csp}");
    assert!(csp.contains("sandbox"), "csp={csp}");
    assert_eq!(
        resp.headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
}

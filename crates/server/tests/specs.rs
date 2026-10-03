use std::fs;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use renderwright_server::{Config, app};
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn minimal() -> PathBuf {
    manifest("../../examples/minimal")
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Bytes) {
    request(app, Method::GET, uri, None).await
}

async fn post(app: &Router, uri: &str, body: Value) -> (StatusCode, Bytes) {
    request(app, Method::POST, uri, Some(body)).await
}

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Bytes) {
    let request = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(body) => request
            .header(axum::http::header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, body)
}

/// A root holding a copy of `examples/minimal` at the given directory.
fn server(dirs: &[&str]) -> (TempDir, Router) {
    let root = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&minimal()).unwrap();
    for dir in dirs {
        renderwright_spec::save(&spec, &root.path().join(dir)).unwrap();
    }
    let app = app(Config {
        root: root.path().to_owned(),
        chrome: None,
        viewer: None,
        allow_save: false,
    })
    .unwrap();
    (root, app)
}

/// Roots the server at the directory holding both checkouts, as the preview does, and checks
/// that `jinni/design` and the bundled examples are listed and every listed spec loads.
#[tokio::test]
async fn specs_lists_and_loads_jinni_design_and_the_bundled_examples() {
    let root = manifest("../../..");
    if !root.join("jinni/design/spec.yaml").exists() {
        eprintln!("skipping: {} has no jinni/design checkout", root.display());
        return;
    }
    let app = app(Config {
        root: root.clone(),
        chrome: None,
        viewer: None,
        allow_save: false,
    })
    .unwrap();

    let (status, body) = get(&app, "/v1/specs").await;
    assert_eq!(status, StatusCode::OK);
    let entries: Vec<Value> = serde_json::from_slice(&body).unwrap();
    let paths: Vec<&str> = entries
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    for want in [
        "jinni/design",
        "renderwright/examples/minimal",
        "renderwright/examples/spacex",
        "renderwright/examples/mantine-contract",
    ] {
        assert!(paths.contains(&want), "{want} missing from {paths:?}");
    }

    for path in &paths {
        let (status, body) = post(&app, "/v1/specs", serde_json::json!({"path": path})).await;
        assert_eq!(
            status,
            StatusCode::CREATED,
            "loading `{path}` failed: {}",
            String::from_utf8_lossy(&body)
        );
    }
}

#[tokio::test]
async fn specs_skips_node_modules_target_and_dot_directories() {
    let (root, app) = server(&["jinni/design"]);
    for junk in [
        "jinni/design/node_modules/pkg",
        "jinni/design/target/debug",
        "jinni/design/.git",
    ] {
        let dir = root.path().join(junk);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("spec.yaml"), "name: ignored\n").unwrap();
    }
    let (status, body) = get(&app, "/v1/specs").await;
    assert_eq!(status, StatusCode::OK);
    let entries: Vec<Value> = serde_json::from_slice(&body).unwrap();
    let paths: Vec<&str> = entries
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["jinni/design"]);
}

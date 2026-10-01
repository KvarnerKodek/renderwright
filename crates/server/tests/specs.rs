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
    })
    .unwrap();
    (root, app)
}

#[tokio::test]
async fn specs_lists_a_spec_nested_under_a_directory_like_jinni_design() {
    let (_root, app) = server(&["jinni/design"]);
    let (status, body) = get(&app, "/v1/specs").await;
    assert_eq!(status, StatusCode::OK);
    let entries: Vec<Value> = serde_json::from_slice(&body).unwrap();
    let paths: Vec<&str> = entries
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["jinni/design"]);
    assert_eq!(entries[0]["name"], "minimal");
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

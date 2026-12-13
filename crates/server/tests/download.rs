use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use renderwright_server::{Config, app};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn minimal() -> PathBuf {
    manifest("../../fixtures/application/minimal")
}

struct Reply {
    status: StatusCode,
    content_type: String,
    body: Bytes,
}

async fn call(app: &Router, method: Method, uri: &str, body: Option<Value>) -> Reply {
    let request = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(body) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        content_type,
        body,
    }
}

async fn get(app: &Router, uri: &str) -> Reply {
    call(app, Method::GET, uri, None).await
}

async fn post(app: &Router, uri: &str, body: Value) -> Reply {
    call(app, Method::POST, uri, Some(body)).await
}

async fn load(app: &Router, path: &str) -> String {
    let reply = post(app, "/v1/specs", json!({"path": path})).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.content_type);
    let loaded: Value = serde_json::from_slice(&reply.body).unwrap();
    loaded["id"].as_str().unwrap().to_owned()
}

/// A root holding a copy of fixtures/application/minimal at `minimal/`, plus a stray file the manifest
/// does not name, and the app serving it.
fn server() -> (TempDir, Router) {
    let root = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&minimal()).unwrap();
    let dir = root.path().join("minimal");
    renderwright_spec::save(&spec, &dir).unwrap();
    fs::write(dir.join("README.md"), "not part of the spec").unwrap();
    let app = app(Config {
        root: root.path().to_owned(),
        chrome: None,
        viewer: None,
        allow_save: false,
    })
    .unwrap();
    (root, app)
}

fn zip_entries(bytes: &Bytes) -> BTreeSet<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned())
        .collect()
}

#[tokio::test]
async fn zip_holds_exactly_the_spec_files_named_by_the_manifest() {
    let (root, app) = server();
    let id = load(&app, "minimal").await;

    let reply = get(&app, &format!("/v1/specs/{id}/zip")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.content_type, "application/zip");

    let manifest = renderwright_spec::read_manifest(&root.path().join("minimal")).unwrap();
    let want: BTreeSet<String> = renderwright_spec::inputs(&manifest)
        .into_iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    let got = zip_entries(&reply.body);
    assert_eq!(
        got, want,
        "zip entries must be exactly the manifest's files"
    );
    assert!(
        !got.contains("README.md"),
        "a stray file beside the spec must not be zipped"
    );

    let mut archive = zip::ZipArchive::new(Cursor::new(reply.body.to_vec())).unwrap();
    let mut spec_yaml = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("spec.yaml").unwrap(), &mut spec_yaml)
        .unwrap();
    assert_eq!(
        spec_yaml,
        fs::read_to_string(root.path().join("minimal/spec.yaml")).unwrap()
    );
}

#[tokio::test]
async fn zip_refuses_a_spec_file_that_links_outside_the_root() {
    let (root, app) = server();
    let id = load(&app, "minimal").await;

    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("button.yaml");
    fs::write(&secret, "primitive: button\n").unwrap();
    let button = root.path().join("minimal/components/button.yaml");
    fs::remove_file(&button).unwrap();
    std::os::unix::fs::symlink(&secret, &button).unwrap();

    let reply = get(&app, &format!("/v1/specs/{id}/zip")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn zip_answers_not_found_for_an_unknown_spec() {
    let (_root, app) = server();
    let reply = get(&app, "/v1/specs/missing/zip").await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

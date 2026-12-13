use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use http_body_util::BodyExt;
use renderwright_server::{Config, MAX_SPECS, app};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

const HOME: &str = "screen=home&breakpoint=desktop&theme=dark";

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn minimal() -> PathBuf {
    manifest("../../fixtures/application/minimal")
}

fn layout() -> PathBuf {
    manifest("../../fixtures/application/layout")
}

fn chrome() -> PathBuf {
    let out = std::process::Command::new(manifest("../../tools/chromium.sh"))
        .output()
        .unwrap();
    assert!(out.status.success(), "tools/chromium.sh failed");
    PathBuf::from(String::from_utf8(out.stdout).unwrap().trim())
}

/// A root holding a copy of fixtures/application/minimal at `minimal/`, and the app serving it.
fn server(chrome: Option<PathBuf>) -> (TempDir, Router) {
    let root = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&minimal()).unwrap();
    renderwright_spec::save(&spec, &root.path().join("minimal")).unwrap();
    let app = app(Config {
        root: root.path().to_owned(),
        chrome,
        viewer: None,
        allow_save: true,
    })
    .unwrap();
    (root, app)
}

struct Reply {
    status: StatusCode,
    content_type: String,
    body: Bytes,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&self.body)))
    }

    fn errors(&self) -> Vec<String> {
        serde_json::from_value(self.json()["errors"].clone()).unwrap()
    }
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
    Reply {
        status: response.status(),
        content_type,
        body: response.into_body().collect().await.unwrap().to_bytes(),
    }
}

async fn get(app: &Router, uri: &str) -> Reply {
    call(app, Method::GET, uri, None).await
}

async fn load(app: &Router, path: &str) -> String {
    let reply = call(
        app,
        Method::POST,
        "/v1/specs",
        Some(json!({ "path": path })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    reply.json()["id"].as_str().unwrap().to_owned()
}

async fn patch(app: &Router, id: &str, ops: Value) -> Reply {
    call(app, Method::PATCH, &format!("/v1/specs/{id}"), Some(ops)).await
}

async fn save(app: &Router, id: &str, path: &str) -> Reply {
    let uri = format!("/v1/specs/{id}/save");
    call(app, Method::POST, &uri, Some(json!({ "path": path }))).await
}

fn documented(api: &Value) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for (path, item) in api["paths"].as_object().unwrap() {
        for method in item.as_object().unwrap().keys() {
            out.insert((method.to_uppercase(), path.clone()));
        }
    }
    out
}

fn golden(name: &str) -> String {
    fs::read_to_string(manifest("../render/tests/golden").join(name)).unwrap()
}

fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (be(16), be(20))
}

#[tokio::test]
async fn every_route_answers_and_every_answering_route_is_documented() {
    let (_root, app) = server(Some(chrome()));
    let id = load(&app, "minimal").await;
    let other = load(&app, "minimal").await;
    let routes: Vec<(Method, &str, String, Option<Value>, StatusCode)> = vec![
        (
            Method::GET,
            "/v1/health",
            "/v1/health".into(),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/openapi.json",
            "/v1/openapi.json".into(),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/fonts/{name}",
            "/v1/fonts/Inter.woff2".into(),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs",
            "/v1/specs".into(),
            None,
            StatusCode::OK,
        ),
        (
            Method::POST,
            "/v1/specs",
            "/v1/specs".into(),
            Some(json!({"path": "minimal"})),
            StatusCode::CREATED,
        ),
        (
            Method::GET,
            "/v1/specs/{id}",
            format!("/v1/specs/{id}"),
            None,
            StatusCode::OK,
        ),
        (
            Method::PATCH,
            "/v1/specs/{id}",
            format!("/v1/specs/{id}"),
            Some(json!([])),
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs/{id}/validate",
            format!("/v1/specs/{id}/validate"),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs/{id}/matrix",
            format!("/v1/specs/{id}/matrix"),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs/{id}/render",
            format!("/v1/specs/{id}/render?{HOME}"),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs/{id}/export",
            format!("/v1/specs/{id}/export?{HOME}"),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs/{id}/snapshot",
            format!("/v1/specs/{id}/snapshot?{HOME}"),
            None,
            StatusCode::OK,
        ),
        (
            Method::POST,
            "/v1/specs/{id}/save",
            format!("/v1/specs/{id}/save"),
            Some(json!({"path": "out"})),
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/diff",
            format!("/v1/diff?old={id}&new={other}"),
            None,
            StatusCode::OK,
        ),
        (
            Method::GET,
            "/v1/specs/{id}/zip",
            format!("/v1/specs/{id}/zip"),
            None,
            StatusCode::OK,
        ),
    ];
    for (method, _, uri, body, want) in &routes {
        let reply = call(&app, method.clone(), uri, body.clone()).await;
        assert_eq!(reply.status, *want, "{method} {uri}: {:?}", reply.body);
    }

    let api = get(&app, "/v1/openapi.json").await.json();
    let tested: BTreeSet<_> = routes
        .iter()
        .map(|(m, path, ..)| (m.to_string(), path.to_string()))
        .collect();
    assert_eq!(documented(&api), tested);

    let methods = [
        Method::GET,
        Method::POST,
        Method::PUT,
        Method::PATCH,
        Method::DELETE,
    ];
    for (_, path, uri, ..) in &routes {
        for method in &methods {
            if tested.contains(&(method.to_string(), path.to_string())) {
                continue;
            }
            let reply = call(&app, method.clone(), uri, Some(json!({}))).await;
            assert_eq!(
                reply.status,
                StatusCode::NOT_FOUND,
                "undocumented {method} {uri}"
            );
        }
    }
    for uri in [
        "/",
        "/v1",
        "/v1/specs/1/html",
        "/v1/specs/1/tree",
        "/v2/health",
        "/health",
    ] {
        assert_eq!(get(&app, uri).await.status, StatusCode::NOT_FOUND, "{uri}");
    }
}

#[tokio::test]
async fn health() {
    let (_root, app) = server(None);
    let reply = get(&app, "/v1/health").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({"status": "ok"}));
}

#[tokio::test]
async fn the_viewer_is_served_at_the_root_beside_the_api() {
    let root = tempfile::tempdir().unwrap();
    let viewer = tempfile::tempdir().unwrap();
    std::fs::write(
        viewer.path().join("index.html"),
        "<title>Renderwright</title>",
    )
    .unwrap();
    let app = app(Config {
        root: root.path().to_owned(),
        chrome: None,
        viewer: Some(viewer.path().to_owned()),
        allow_save: false,
    })
    .unwrap();
    let page = get(&app, "/").await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.content_type, "text/html");
    assert_eq!(&page.body[..], b"<title>Renderwright</title>");
    assert_eq!(get(&app, "/v1/health").await.status, StatusCode::OK);
    assert_eq!(get(&app, "/missing.js").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn load_returns_the_spec_the_directory_holds() {
    let (_root, app) = server(None);
    let id = load(&app, "minimal").await;
    let reply = get(&app, &format!("/v1/specs/{id}")).await;
    assert_eq!(reply.status, StatusCode::OK);
    let want = serde_json::to_value(renderwright_spec::load(&minimal()).unwrap()).unwrap();
    assert_eq!(reply.json(), want);
    assert_eq!(get(&app, "/v1/specs/99").await.errors(), ["no spec `99`"]);
}

#[tokio::test]
async fn load_rejects_an_invalid_spec_naming_file_and_path() {
    let (root, app) = server(None);
    let button = root.path().join("minimal/components/button.yaml");
    let text = fs::read_to_string(&button).unwrap();
    fs::write(
        &button,
        text.replace("color: '{color.bg}'", "color: '#fff'"),
    )
    .unwrap();
    let reply = call(
        &app,
        Method::POST,
        "/v1/specs",
        Some(json!({"path": "minimal"})),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        reply.errors(),
        [
            "components/button.yaml:variants.primary.color: expected a {token} reference to a color token, found literal `#fff`"
        ]
    );
    let reply = call(
        &app,
        Method::POST,
        "/v1/specs",
        Some(json!({"path": "absent"})),
    )
    .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn load_refuses_directories_outside_the_root() {
    let (root, app) = server(None);
    let outside = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&minimal()).unwrap();
    renderwright_spec::save(&spec, outside.path()).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
    let escape = format!(
        "../{}",
        outside.path().file_name().unwrap().to_str().unwrap()
    );
    for path in [
        escape.as_str(),
        outside.path().to_str().unwrap(),
        "link",
        "minimal/../../x",
    ] {
        let reply = call(
            &app,
            Method::POST,
            "/v1/specs",
            Some(json!({ "path": path })),
        )
        .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{path}");
        assert!(
            reply.errors()[0].ends_with("is not a directory under the root"),
            "{path}"
        );
    }
}

#[tokio::test]
async fn load_reads_no_file_that_links_outside_the_root() {
    let (root, app) = server(None);
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("button.yaml");
    fs::write(&secret, "primitive: button\nprops:\n  color: 'hunter2'\n").unwrap();
    for (name, target) in [
        ("leak", secret.clone()),
        ("probe", outside.path().join("absent.yaml")),
    ] {
        let dir = root.path().join(name);
        let spec = renderwright_spec::load(&minimal()).unwrap();
        renderwright_spec::save(&spec, &dir).unwrap();
        let button = dir.join("components/button.yaml");
        fs::remove_file(&button).unwrap();
        std::os::unix::fs::symlink(&target, &button).unwrap();
        let reply = call(
            &app,
            Method::POST,
            "/v1/specs",
            Some(json!({ "path": name })),
        )
        .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{name}");
        assert_eq!(
            reply.errors(),
            [format!(
                "`{name}/components/button.yaml` is not a directory under the root"
            )]
        );
    }
    let manifest = root.path().join("manifest");
    fs::create_dir(&manifest).unwrap();
    std::os::unix::fs::symlink(outside.path().join("spec.yaml"), manifest.join("spec.yaml"))
        .unwrap();
    let reply = call(
        &app,
        Method::POST,
        "/v1/specs",
        Some(json!({"path": "manifest"})),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_route_the_document_does_not_list_does_not_answer() {
    #[utoipa::path(get, path = "/listed", responses((status = OK)))]
    async fn listed() {}
    let (router, api) = utoipa_axum::router::OpenApiRouter::<()>::new()
        .routes(utoipa_axum::routes!(listed))
        .route("/unlisted", axum::routing::get(|| async {}))
        .route("/listed", axum::routing::post(|| async {}))
        .split_for_parts();
    let app = renderwright_server::documented_only(router, &api);
    assert_eq!(get(&app, "/listed").await.status, StatusCode::OK);
    assert_eq!(
        call(&app, Method::HEAD, "/listed", None).await.status,
        StatusCode::OK
    );
    assert_eq!(get(&app, "/unlisted").await.status, StatusCode::NOT_FOUND);
    let post = call(&app, Method::POST, "/listed", None).await;
    assert_eq!(post.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_document_names_this_api_and_its_version() {
    let (_root, app) = server(None);
    let info = &get(&app, "/v1/openapi.json").await.json()["info"];
    assert_eq!(info["title"], "renderwright");
    assert_eq!(info["version"], "1");
    assert_eq!(info.get("contact"), None);
    assert_eq!(info.get("license"), None);
}

#[tokio::test]
async fn loading_past_the_limit_forgets_the_spec_least_recently_used() {
    let (_root, app) = server(None);
    let edited = load(&app, "minimal").await;
    let idle = load(&app, "minimal").await;
    for _ in 2..MAX_SPECS {
        load(&app, "minimal").await;
    }
    let op = json!([{"op": "replace", "path": "/name", "value": "kept"}]);
    assert_eq!(patch(&app, &edited, op).await.status, StatusCode::OK);
    let last = load(&app, "minimal").await;
    assert_eq!(
        get(&app, &format!("/v1/specs/{idle}")).await.errors(),
        [format!("no spec `{idle}`")]
    );
    assert_eq!(
        get(&app, &format!("/v1/specs/{edited}")).await.json()["name"],
        "kept"
    );
    assert_eq!(
        get(&app, &format!("/v1/specs/{last}")).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn the_html_render_carries_the_fonts_the_api_serves() {
    let (_root, app) = server(None);
    assert_ne!(
        renderwright_render::FONTS[0].1,
        renderwright_render::FONTS[1].1,
        "Geist is served with its own font data"
    );
    assert_ne!(
        renderwright_render::FONTS[2].1,
        renderwright_render::FONTS[3].1,
        "Geist Mono is served with its own font data"
    );
    let id = load(&app, "minimal").await;
    let html = get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=html")).await;
    let html = String::from_utf8(html.body.to_vec()).unwrap();
    for (name, bytes) in renderwright_render::FONTS {
        let url = format!("{}{name}", renderwright_render::FONTS_PATH);
        assert!(html.contains(&format!("src:url({url})")), "{url} in {html}");
        let font = get(&app, &url).await;
        assert_eq!(
            (font.status, font.content_type.as_str()),
            (StatusCode::OK, "font/woff2")
        );
        assert_eq!(&font.body[..], *bytes);
    }
    assert!(html.contains("animation:none!important"), "{html}");
    assert_eq!(
        get(&app, "/v1/fonts/nope.woff2").await.status,
        StatusCode::NOT_FOUND
    );
}

/// The headless shells this process started.
#[cfg(target_os = "macos")]
fn chrome_children() -> Vec<String> {
    let me = std::process::id().to_string();
    let output = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid=,comm="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?;
            (fields.next()? == me && line.contains("chrome-headless-shell"))
                .then(|| pid.to_string())
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn chrome_children() -> Vec<String> {
    let me = std::process::id().to_string();
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|e| {
            let pid = e.ok()?.file_name().into_string().ok()?;
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            let (comm, rest) = stat.split_once(") ")?;
            let ppid = rest.split(' ').nth(1)?;
            (ppid == me && comm.contains("chrome")).then_some(pid)
        })
        .collect()
}

#[tokio::test]
async fn a_render_after_the_browser_died_relaunches_it() {
    let (_root, app) = server(Some(chrome()));
    let id = load(&app, "minimal").await;
    let uri = format!("/v1/specs/{id}/render?{HOME}");
    assert_eq!(get(&app, &uri).await.status, StatusCode::OK);
    let shells = chrome_children();
    assert!(!shells.is_empty(), "no headless shell under this process");
    for pid in &shells {
        let killed = std::process::Command::new("kill")
            .args(["-9", pid])
            .status()
            .unwrap();
        assert!(killed.success());
    }
    let png = get(&app, &uri).await;
    assert_eq!(
        png.status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&png.body)
    );
    let export = get(&app, &format!("/v1/specs/{id}/export?{HOME}")).await;
    assert_eq!(export.status, StatusCode::OK);
}

#[tokio::test]
async fn a_snapshot_carries_the_same_png_and_text_as_separate_render_and_export() {
    let (_root, app) = server(Some(chrome()));
    let id = load(&app, "minimal").await;
    let render = get(&app, &format!("/v1/specs/{id}/render?{HOME}")).await;
    let export = get(&app, &format!("/v1/specs/{id}/export?{HOME}")).await;
    let snapshot = get(&app, &format!("/v1/specs/{id}/snapshot?{HOME}")).await;
    assert_eq!(snapshot.status, StatusCode::OK, "{:?}", snapshot.body);

    let body = snapshot.json();
    let png = STANDARD.decode(body["png"].as_str().unwrap()).unwrap();
    assert_eq!(png, render.body.to_vec(), "same PNG as a standalone render");
    assert_eq!(
        body["text"],
        export.json()["text"],
        "same outline as a standalone export"
    );
}

#[tokio::test]
async fn a_pdf_reflects_the_edited_spec() {
    let (_root, app) = server(Some(chrome()));
    let id = load(&app, "minimal").await;
    let edit = patch(
        &app,
        &id,
        json!([{"op":"replace","path":"/screens/home/title","value":"Edited"}]),
    )
    .await;
    assert_eq!(edit.status, StatusCode::OK);
    let pdf = get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=pdf")).await;
    assert_eq!(pdf.status, StatusCode::OK);
    assert_eq!(pdf.content_type, "application/pdf");
    assert!(pdf.body.starts_with(b"%PDF-"));
    let html = get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=html")).await;
    assert!(String::from_utf8_lossy(&html.body).contains("<title>Edited</title>"));
}

#[tokio::test]
async fn the_document_lists_all_render_formats() {
    let (_root, app) = server(None);
    let api = get(&app, "/v1/openapi.json").await.json();
    let ok = &api["paths"]["/v1/specs/{id}/render"]["get"]["responses"]["200"]["content"];
    let types: Vec<&String> = ok.as_object().unwrap().keys().collect();
    assert_eq!(types, ["image/png", "text/html", "application/pdf"]);
}

/// The viewer's conformance test reads this snapshot; `RENDERWRIGHT_BLESS=1` rewrites it.
#[tokio::test]
async fn the_viewer_snapshot_is_the_served_document() {
    let (_root, app) = server(None);
    let api = get(&app, "/v1/openapi.json").await.json();
    let served = serde_json::to_string_pretty(&api).unwrap() + "\n";
    let path = manifest("../../viewer/openapi.json");
    if std::env::var_os("RENDERWRIGHT_BLESS").is_some() {
        fs::write(&path, &served).unwrap();
    }
    let committed = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == served,
        "viewer/openapi.json is stale; rerun with RENDERWRIGHT_BLESS=1"
    );
}

#[tokio::test]
async fn edit_applies_a_json_patch_and_diff_reports_it() {
    let (_root, app) = server(None);
    let old = load(&app, "minimal").await;
    let new = load(&app, "minimal").await;
    let variant = "/screens/home/body/0/children/1/variant";
    let reply = patch(
        &app,
        &new,
        json!([{"op": "replace", "path": variant, "value": "secondary"}]),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json().pointer(variant), Some(&json!("secondary")));
    let changes = get(&app, &format!("/v1/diff?old={old}&new={new}"))
        .await
        .json();
    assert_eq!(
        changes,
        json!({"changes": [
            "home/hero/button#cta.variant: primary -> secondary",
            "home/hero/button#cta.props.background: {color.accent} -> {color.bg}",
            "home/hero/button#cta.props.color: {color.bg} -> {color.ink}",
        ]})
    );
    let same = get(&app, &format!("/v1/diff?old={old}&new={old}"))
        .await
        .json();
    assert_eq!(same, json!({"changes": []}));
}

#[tokio::test]
async fn an_edit_that_breaks_validation_is_kept_and_reported() {
    let (_root, app) = server(Some(PathBuf::from("/nonexistent/chrome")));
    let id = load(&app, "minimal").await;
    let valid = get(&app, &format!("/v1/specs/{id}/validate")).await.json();
    assert_eq!(valid, json!({"valid": true, "errors": []}));
    let color = "/components/button/variants/primary/color";
    let reply = patch(
        &app,
        &id,
        json!([{"op": "replace", "path": color, "value": "#fff"}]),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    let error = "components/button.yaml:variants.primary.color: expected a {token} reference to a color token, found literal `#fff`";
    let invalid = get(&app, &format!("/v1/specs/{id}/validate")).await.json();
    assert_eq!(invalid, json!({"valid": false, "errors": [error]}));
    for uri in [
        format!("/v1/specs/{id}/render?{HOME}"),
        format!("/v1/specs/{id}/render?{HOME}&format=html"),
        format!("/v1/specs/{id}/export?{HOME}"),
    ] {
        let reply = get(&app, &uri).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{uri}");
        assert_eq!(reply.errors(), [error]);
    }
    let reply = save(&app, &id, "out").await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.errors(), [error]);
}

#[tokio::test]
async fn an_edit_that_breaks_structure_is_refused() {
    let (_root, app) = server(None);
    let id = load(&app, "minimal").await;
    let before = get(&app, &format!("/v1/specs/{id}")).await.json();
    let cases = [
        (
            json!([{"op": "add", "path": "/components/button/colour", "value": 1}]),
            "components/button.yaml:colour: expected one of `primitive`, `props`, `variants`, `states`, `variant_states`, `at`, `children`, `mantine`, found field `colour`",
        ),
        (
            json!([{"op": "replace", "path": "/themes/dark/color/$type", "value": "hue"}]),
            "tokens/dark.tokens.json:color.$type: expected a DTCG token type, found string `hue`",
        ),
        (
            json!([{"op": "replace", "path": "/breakpoints/mobile/width", "value": "wide"}]),
            "spec.yaml:breakpoints.mobile.width: expected u32, found string \"wide\"",
        ),
        (
            json!([{"op": "move", "from": "/screens/home", "path": "/screens/..~1x"}]),
            "spec.yaml:screens[0]: expected a unique name of [a-z0-9_-] starting with a letter or digit, found `../x`",
        ),
    ];
    for (ops, want) in cases {
        let reply = patch(&app, &id, ops).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply.errors(), [want]);
    }
    let reply = patch(
        &app,
        &id,
        json!([{"op": "remove", "path": "/screens/about"}]),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(get(&app, &format!("/v1/specs/{id}")).await.json(), before);
}

#[tokio::test]
async fn matrix_lists_every_cell_as_render_parameters() {
    let (_root, app) = server(None);
    let id = load(&app, "minimal").await;
    let cells = get(&app, &format!("/v1/specs/{id}/matrix")).await.json();
    let cells = cells.as_array().unwrap();
    let want = renderwright_render::matrix(&renderwright_spec::load(&minimal()).unwrap());
    assert_eq!(cells.len(), want.len());
    assert_eq!(
        cells[0],
        json!({"component": "button", "variant": "primary", "state": "default", "breakpoint": "desktop", "theme": "dark"})
    );
    assert_eq!(
        cells.last().unwrap(),
        &json!({"screen": "home", "breakpoint": "mobile", "theme": "light"})
    );
}

#[tokio::test]
async fn an_unchanged_spec_is_validated_once() {
    let (_root, app) = server(Some(chrome()));
    let id = load(&app, "minimal").await;
    let before = renderwright_spec::validate_calls();

    get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=html")).await;
    let after_first = renderwright_spec::validate_calls();
    assert_eq!(after_first - before, 1, "the first render must validate");

    get(&app, &format!("/v1/specs/{id}/export?{HOME}")).await;
    let after_second = renderwright_spec::validate_calls();
    assert_eq!(
        after_second, after_first,
        "an unchanged spec must not be validated again"
    );

    let variant = "/screens/home/body/0/children/1/variant";
    patch(
        &app,
        &id,
        json!([{"op": "replace", "path": variant, "value": "secondary"}]),
    )
    .await;

    get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=html")).await;
    let after_edit = renderwright_spec::validate_calls();
    assert_eq!(
        after_edit - after_second,
        1,
        "an edited spec must be validated again, exactly once"
    );
}

#[tokio::test]
async fn render_and_export_every_level_and_a_crop() {
    let (_root, app) = server(Some(chrome()));
    let id = load(&app, "minimal").await;

    let png = get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=png")).await;
    assert_eq!(
        (png.status, png.content_type.as_str()),
        (StatusCode::OK, "image/png")
    );
    assert_eq!(png_size(&png.body).0, 1280);
    let html = get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=html")).await;
    assert_eq!(html.content_type, "text/html; charset=utf-8");
    let html = String::from_utf8(html.body.to_vec()).unwrap();
    assert!(html.contains("data-rw-component=\"button\""), "{html}");

    for level in ["L0", "L1", "L2"] {
        let export = get(&app, &format!("/v1/specs/{id}/export?{HOME}&level={level}"))
            .await
            .json();
        assert_eq!(
            export["text"],
            golden(&format!("home-desktop-dark.{level}.txt")),
            "{level}"
        );
        assert_eq!(export["issues"], json!([]));
        assert_eq!(export["crop"], Value::Null);
    }
    let button = "component=button&variant=secondary&state=disabled&breakpoint=mobile&theme=light";
    let export = get(&app, &format!("/v1/specs/{id}/export?{button}&level=L1"))
        .await
        .json();
    assert_eq!(export["text"], golden("button-secondary-disabled.L1.txt"));

    let l2 = get(
        &app,
        &format!("/v1/specs/{id}/export?{HOME}&level=L2&crop=cta"),
    )
    .await
    .json();
    let crop = STANDARD.decode(l2["crop"].as_str().unwrap()).unwrap();
    let text = l2["text"].as_str().unwrap();
    let cta = text.lines().find(|l| l.contains("button#cta")).unwrap();
    let size = png_size(&crop);
    assert!(
        cta.contains(&format!(",{},{}", size.0, size.1)),
        "{cta} vs {size:?}"
    );

    let scoped = |query: &str| format!("/v1/specs/{id}/export?{HOME}&{query}");
    let cta = get(&app, &scoped("level=L1&node=cta")).await.json();
    let full = golden("home-desktop-dark.L1.txt");
    let cta_line = full
        .lines()
        .find(|l| l.contains("button#cta"))
        .unwrap()
        .trim_start();
    assert_eq!(
        cta["text"],
        format!("screens/home/desktop/dark node=cta\n{cta_line}\n")
    );
    let top = get(&app, &scoped("depth=1")).await.json();
    assert_eq!(
        top["text"],
        "screens/home/desktop/dark depth=1\ncard#hero +2\n"
    );
    let issues = get(&app, &scoped("issues_only=true")).await.json();
    assert_eq!(issues["text"], "screens/home/desktop/dark issues\n");
    assert_eq!(issues["issues"], json!([]));
    let matched = get(&app, &scoped("level=L1&match=button&match_variant=primary"))
        .await
        .json();
    assert_eq!(
        matched["text"],
        format!("screens/home/desktop/dark match=button match_variant=primary\n{cta_line}\n")
    );
    let none = get(&app, &scoped("match=button&match_variant=secondary"))
        .await
        .json();
    assert_eq!(
        none["text"],
        "screens/home/desktop/dark match=button match_variant=secondary\n"
    );
    let nowhere = get(&app, &scoped("node=nope")).await;
    assert_eq!(nowhere.status, StatusCode::NOT_FOUND);
    assert_eq!(nowhere.errors(), ["no node with id `nope` in the render"]);

    let missing = get(&app, &format!("/v1/specs/{id}/export?{HOME}&crop=nope")).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.errors(), ["no node with id `nope` in the render"]);
    let unknown = get(
        &app,
        &format!("/v1/specs/{id}/render?screen=home&breakpoint=tv&theme=dark"),
    )
    .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.errors(), ["no breakpoint `tv` in the spec"]);
    let both = get(
        &app,
        &format!("/v1/specs/{id}/render?{HOME}&component=button"),
    )
    .await;
    assert_eq!(both.status, StatusCode::BAD_REQUEST);
    let level = get(&app, &format!("/v1/specs/{id}/export?{HOME}&level=L9")).await;
    assert_eq!(level.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn render_without_a_browser_is_unavailable_but_html_is_not() {
    let (_root, app) = server(None);
    let id = load(&app, "minimal").await;
    let png = get(&app, &format!("/v1/specs/{id}/render?{HOME}")).await;
    assert_eq!(png.status, StatusCode::SERVICE_UNAVAILABLE);
    let export = get(&app, &format!("/v1/specs/{id}/export?{HOME}")).await;
    assert_eq!(export.status, StatusCode::SERVICE_UNAVAILABLE);
    let html = get(&app, &format!("/v1/specs/{id}/render?{HOME}&format=html")).await;
    assert_eq!(html.status, StatusCode::OK);
}

fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push((
                    path.strip_prefix(dir).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                ));
            }
        }
    }
    out.sort();
    out
}

#[tokio::test]
async fn save_answers_forbidden_unless_allow_save_is_set() {
    let root = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&minimal()).unwrap();
    renderwright_spec::save(&spec, &root.path().join("minimal")).unwrap();
    let app = app(Config {
        root: root.path().to_owned(),
        chrome: None,
        viewer: None,
        allow_save: false,
    })
    .unwrap();
    let id = load(&app, "minimal").await;
    let reply = save(&app, &id, "designs/copy").await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert!(!root.path().join("designs/copy").exists());
}

#[tokio::test]
async fn save_writes_canonical_files_to_the_chosen_directory() {
    let (root, app) = server(None);
    let id = load(&app, "minimal").await;
    let reply = save(&app, &id, "designs/copy").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({"path": "designs/copy"}));
    assert_eq!(files(&root.path().join("designs/copy")), files(&minimal()));
    let again = load(&app, "designs/copy").await;
    let (a, b) = (
        get(&app, &format!("/v1/specs/{id}")).await.json(),
        get(&app, &format!("/v1/specs/{again}")).await.json(),
    );
    assert_eq!(a, b);
}

#[tokio::test]
async fn save_never_writes_outside_the_root() {
    let (root, app) = server(None);
    let id = load(&app, "minimal").await;
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
    let trap = root.path().join("trap");
    fs::create_dir(&trap).unwrap();
    std::os::unix::fs::symlink(outside.path(), trap.join("screens")).unwrap();
    let file = root.path().join("file");
    fs::create_dir_all(file.join("tokens")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("x.json"),
        file.join("tokens/dark.tokens.json"),
    )
    .unwrap();
    let escape = format!(
        "../{}",
        outside.path().file_name().unwrap().to_str().unwrap()
    );
    let absolute = outside.path().join("abs");
    for path in [
        escape.as_str(),
        absolute.to_str().unwrap(),
        "link",
        "link/deeper/still",
        "designs/../../up",
        "trap",
        "file",
    ] {
        let reply = save(&app, &id, path).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{path}");
        assert!(
            reply.errors()[0].ends_with("is not a directory under the root"),
            "{path}"
        );
    }
    assert_eq!(files(outside.path()), vec![]);
    assert!(!root.path().join("designs").exists());
    assert_eq!(fs::read_dir(&trap).unwrap().count(), 1);
}

#[tokio::test]
async fn the_layout_example_renders_its_home_screen() {
    let root = tempfile::tempdir().unwrap();
    let spec = renderwright_spec::load(&layout()).unwrap();
    renderwright_spec::save(&spec, &root.path().join("layout")).unwrap();
    let app = app(Config {
        root: root.path().to_owned(),
        chrome: Some(chrome()),
        viewer: None,
        allow_save: false,
    })
    .unwrap();
    let id = load(&app, "layout").await;

    let sections = [
        "Get started",
        "Section summary",
        "Items shown",
        "Update history",
        "Footer text",
    ];

    for breakpoint in ["desktop", "mobile"] {
        let uri = format!("/v1/specs/{id}/render?screen=home&breakpoint={breakpoint}&theme=dark");
        let html = get(&app, &format!("{uri}&format=html")).await;
        assert_eq!(html.status, StatusCode::OK, "{}", breakpoint);
        let html = String::from_utf8(html.body.to_vec()).unwrap();
        for text in sections {
            assert!(html.contains(text), "{breakpoint}: missing {text:?}");
        }

        let png = get(&app, &uri).await;
        assert_eq!(png.status, StatusCode::OK, "{}", breakpoint);
        assert!(png.body.starts_with(b"\x89PNG"));
    }
}

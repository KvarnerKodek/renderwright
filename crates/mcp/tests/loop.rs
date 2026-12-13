use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, ContentBlock},
    service::RunningService,
    transport::TokioChildProcess,
};
use serde_json::{Value, json};

const LOW_CONTRAST: &str = "{color.line}";
const PRIMARY: &str = "/components/button/variants/primary";

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cargo_json(args: &[&str]) -> Vec<Value> {
    let out = Command::new(env!("CARGO"))
        .args(args)
        .current_dir(workspace())
        .stderr(Stdio::inherit())
        .output()
        .expect("cargo runs");
    assert!(out.status.success(), "cargo {args:?} failed");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn the_mcp_crate_depends_on_no_renderwright_crate() {
    let metadata = cargo_json(&["metadata", "--format-version", "1", "--no-deps"]);
    let mcp = metadata[0]["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "renderwright-mcp")
        .expect("renderwright-mcp is a workspace member");
    let names: Vec<&str> = mcp["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"rmcp"), "{names:?}");
    let own: Vec<&&str> = names
        .iter()
        .filter(|n| n.starts_with("renderwright"))
        .collect();
    assert!(own.is_empty(), "renderwright-mcp depends on {own:?}");
}

struct Api(Child);

impl Drop for Api {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_some() {
            return;
        }
        let _ = Command::new("kill")
            .args(["-TERM", &self.0.id().to_string()])
            .status();
        let _ = self.0.wait();
    }
}

fn server_binary() -> PathBuf {
    cargo_json(&[
        "build",
        "-j2",
        "-p",
        "renderwright-server",
        "--bin",
        "renderwright-server",
        "--message-format=json",
    ])
    .iter()
    .find_map(|m| m["executable"].as_str().map(PathBuf::from))
    .expect("cargo built the server")
}

fn chrome() -> String {
    let out = Command::new(workspace().join("tools/chromium.sh"))
        .output()
        .unwrap();
    assert!(out.status.success(), "tools/chromium.sh failed");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

async fn start_api(root: &Path) -> (Api, String) {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let child = Command::new(server_binary())
        .env("RENDERWRIGHT_ROOT", root)
        .env("RENDERWRIGHT_CHROME", chrome())
        .env("RENDERWRIGHT_ALLOW_SAVE", "1")
        .env("RENDERWRIGHT_ADDR", &addr)
        .spawn()
        .unwrap();
    let api = Api(child);
    let url = format!("http://{addr}");
    for _ in 0..100 {
        if reqwest::get(format!("{url}/v1/health"))
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return (api, url);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the API never answered /v1/health");
}

type Client = RunningService<RoleClient, ()>;

struct Reply {
    error: bool,
    text: String,
    images: usize,
    /// Each content block's kind, in the order the tool returned them.
    kinds: Vec<&'static str>,
}

async fn call(client: &Client, tool: &'static str, args: Value) -> Reply {
    let Value::Object(args) = args else {
        unreachable!()
    };
    let result = client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(args))
        .await
        .unwrap();
    let mut reply = Reply {
        error: result.is_error == Some(true),
        text: String::new(),
        images: 0,
        kinds: Vec::new(),
    };
    for block in result.content {
        match block {
            ContentBlock::Text(t) => {
                reply.text.push_str(&t.text);
                reply.kinds.push("text");
            }
            ContentBlock::Image(i) => {
                assert_eq!(i.mime_type, "image/png");
                reply.images += 1;
                reply.kinds.push("image");
            }
            other => panic!("unexpected content {other:?}"),
        }
    }
    reply
}

async fn ok(client: &Client, tool: &'static str, args: Value) -> Reply {
    let reply = call(client, tool, args.clone()).await;
    assert!(!reply.error, "{tool} {args}: {}", reply.text);
    reply
}

async fn load(client: &Client, path: &str) -> String {
    let reply = ok(client, "load", json!({ "path": path })).await;
    let loaded: Value = serde_json::from_str(&reply.text).unwrap();
    loaded["id"].as_str().unwrap().to_owned()
}

/// The first screen cell the matrix tool lists.
async fn first_screen(client: &Client, id: &str) -> Value {
    let cells = ok(client, "matrix", json!({ "id": id })).await.text;
    let cells: Vec<Value> = cells
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(
        cells.iter().any(|c| c.get("component").is_some()),
        "{cells:?}"
    );
    cells
        .into_iter()
        .find(|c| c.get("screen").is_some())
        .unwrap()
}

async fn export(client: &Client, id: &str, cell: &Value) -> String {
    let mut args = cell.clone();
    args["id"] = json!(id);
    args["level"] = json!("L1");
    ok(client, "export", args).await.text
}

fn set_button_color(id: &str, value: &str) -> Value {
    json!({ "id": id, "patch": [{ "op": "replace", "path": format!("{PRIMARY}/color"), "value": value }] })
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(
                files(&path)
                    .into_iter()
                    .map(|(p, b)| (Path::new(path.file_name().unwrap()).join(p), b)),
            );
        } else {
            out.push((
                path.file_name().unwrap().into(),
                std::fs::read(&path).unwrap(),
            ));
        }
    }
    out.sort();
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_fixes_a_contrast_issue_over_mcp_alone() {
    let root = tempfile::tempdir().unwrap();
    let source = workspace().join("fixtures/application/layout");
    copy_dir(&source, &root.path().join("layout"));
    let (_api, url) = start_api(root.path()).await;

    let mut mcp = tokio::process::Command::new(env!("CARGO_BIN_EXE_renderwright-mcp"));
    mcp.env("RENDERWRIGHT_API", &url);
    let transport = TokioChildProcess::new(mcp).unwrap();
    let client: Client = ().serve(transport).await.unwrap();

    let mut tools: Vec<String> = client
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.name.into_owned())
        .collect();
    tools.sort();
    assert_eq!(
        tools,
        [
            "diff", "edit", "export", "get", "load", "matrix", "render", "review", "save",
            "snapshot", "validate"
        ]
    );

    let id = load(&client, "layout").await;
    let pristine = load(&client, "layout").await;
    let cell = first_screen(&client, &id).await;
    let review = ok(&client, "review", json!({"id":id,"cells":[cell]})).await;
    assert_eq!(review.images, 1);
    assert!(review.text.contains("breakpoint"));
    assert!(!export(&client, &id, &cell).await.contains("contrast"));
    let primary = ok(&client, "get", json!({ "id": id, "pointer": PRIMARY })).await;
    let primary: Value = serde_json::from_str(&primary.text).unwrap();
    assert_eq!(primary["color"], "{color.on-accent}", "{primary}");
    let missing = call(
        &client,
        "get",
        json!({ "id": id, "pointer": "/components/nope" }),
    )
    .await;
    assert!(missing.error, "{}", missing.text);

    ok(&client, "edit", set_button_color(&id, LOW_CONTRAST)).await;
    let validation: Value =
        serde_json::from_str(&ok(&client, "validate", json!({ "id": id })).await.text).unwrap();
    assert_eq!(validation, json!({ "valid": true, "errors": [] }));
    let changes = ok(&client, "diff", json!({ "old": pristine, "new": id }))
        .await
        .text;
    assert!(
        changes.contains("{color.on-accent} -> {color.line}"),
        "{changes}"
    );

    let mut render = cell.clone();
    render["id"] = json!(id);
    let png = ok(&client, "render", render.clone()).await;
    assert_eq!(png.images, 1);
    render["format"] = json!("html");
    let html = ok(&client, "render", render).await;
    assert!(html.text.contains("data-rw"), "{}", html.text);

    let mut snapshot = cell.clone();
    snapshot["id"] = json!(id);
    let snapshot = ok(&client, "snapshot", snapshot).await;
    assert_eq!(snapshot.kinds, ["image", "text"], "{:?}", snapshot.kinds);
    assert!(!snapshot.text.is_empty(), "{}", snapshot.text);

    let broken = export(&client, &id, &cell).await;
    let issue = broken
        .lines()
        .find(|l| l.contains("contrast"))
        .unwrap_or_else(|| panic!("no contrast issue in\n{broken}"));
    assert!(issue.contains("header-cta"), "{issue}");
    let mut only = cell.clone();
    only["id"] = json!(id);
    only["issues_only"] = json!(true);
    let issues = ok(&client, "export", only).await.text;
    assert!(issues.contains("button#header-cta: contrast"), "{issues}");
    assert!(!issues.contains("header#header\n"), "{issues}");

    let unsaved = call(&client, "save", json!({ "id": id, "path": "../escape" })).await;
    assert!(unsaved.error, "{}", unsaved.text);

    ok(&client, "edit", set_button_color(&id, "{color.on-accent}")).await;
    let fixed = export(&client, &id, &cell).await;
    assert!(
        !fixed.contains("contrast") && !fixed.contains("issues:"),
        "{fixed}"
    );
    assert_eq!(
        ok(&client, "diff", json!({ "old": pristine, "new": id }))
            .await
            .text,
        ""
    );

    ok(&client, "save", json!({ "id": id, "path": "saved" })).await;
    let reloaded = load(&client, "saved").await;
    assert_eq!(
        ok(&client, "diff", json!({ "old": pristine, "new": reloaded }))
            .await
            .text,
        ""
    );
    assert_eq!(files(&root.path().join("saved")), files(&source));

    client.cancel().await.unwrap();
}

use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, RequestBuilder, Response, redirect::Policy};
use rmcp::{
    ServiceExt,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    tool, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

type Reply = Result<CallToolResult, String>;

#[derive(Clone)]
struct Renderwright {
    api: String,
    http: Client,
}

#[derive(Deserialize, JsonSchema)]
struct Load {
    /// A spec directory, relative to the API's root.
    path: String,
}

#[derive(Deserialize, JsonSchema)]
struct Id {
    /// The id `load` returned.
    id: String,
}

#[derive(Deserialize, JsonSchema)]
struct Get {
    id: String,
    /// An RFC 6901 JSON Pointer into the spec's JSON form, e.g. `/components/button`; the whole spec when absent.
    pointer: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct Save {
    id: String,
    /// The directory to write, relative to the API's root.
    path: String,
}

#[derive(Deserialize, JsonSchema)]
struct Edit {
    id: String,
    /// An RFC 6902 JSON Patch over the spec's JSON form.
    patch: Vec<Value>,
}

/// A screen, or a component with an optional variant and state, at a breakpoint in a theme.
#[derive(Serialize, Deserialize, JsonSchema)]
struct Cell {
    #[serde(skip_serializing_if = "Option::is_none")]
    screen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    breakpoint: String,
    theme: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Format {
    Png,
    Html,
    Pdf,
}

#[derive(Deserialize, JsonSchema)]
struct Review {
    id: String,
    /// One to six cells returned by matrix.
    cells: Vec<Cell>,
}

#[derive(Deserialize, JsonSchema)]
struct Render {
    id: String,
    #[serde(flatten)]
    cell: Cell,
    /// png (default), html or pdf.
    format: Option<Format>,
    /// With pdf, the file to write the document to.
    out: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct Export {
    id: String,
    #[serde(flatten)]
    cell: Cell,
    /// L0 outline (default), L1 adds layout, tokens and state, L2 adds boxes.
    level: Option<String>,
    /// A node id whose cropped PNG to include.
    crop: Option<String>,
    /// Only the subtree of the node with this id.
    node: Option<String>,
    /// Only the nodes whose component or primitive this is, each with its subtree.
    #[serde(rename = "match")]
    matching: Option<String>,
    /// With `match`, only the matches in this variant.
    match_variant: Option<String>,
    /// With `match`, only the matches in this state.
    match_state: Option<String>,
    /// Only this many levels of nodes; a node with hidden children ends in `+N`.
    depth: Option<usize>,
    /// Only the measured issues.
    issues_only: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct Snapshot {
    id: String,
    #[serde(flatten)]
    cell: Cell,
    /// L0 outline (default), L1 adds layout, tokens and state, L2 adds boxes.
    level: Option<String>,
    /// A node id whose cropped PNG to include, besides the full-cell PNG.
    crop: Option<String>,
    /// Only the subtree of the node with this id.
    node: Option<String>,
    /// Only the nodes whose component or primitive this is, each with its subtree.
    #[serde(rename = "match")]
    matching: Option<String>,
    /// With `match`, only the matches in this variant.
    match_variant: Option<String>,
    /// With `match`, only the matches in this state.
    match_state: Option<String>,
    /// Only this many levels of nodes; a node with hidden children ends in `+N`.
    depth: Option<usize>,
    /// Only the measured issues.
    issues_only: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Diff {
    /// The id of the spec before.
    old: String,
    /// The id of the spec after.
    new: String,
}

#[derive(Serialize)]
struct Query<'a> {
    #[serde(flatten)]
    cell: &'a Cell,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<&'a Format>,
    #[serde(skip_serializing_if = "Option::is_none")]
    level: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    crop: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<&'a str>,
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    matching: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_variant: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_state: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    depth: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issues_only: Option<bool>,
}

#[derive(Deserialize)]
struct ExportBody {
    text: String,
    crop: Option<String>,
}

#[derive(Deserialize)]
struct SnapshotBody {
    png: String,
    text: String,
    crop: Option<String>,
}

#[tool_router(server_handler)]
impl Renderwright {
    #[tool(description = "Load the spec in a directory; returns its id and name")]
    async fn load(&self, Parameters(p): Parameters<Load>) -> Reply {
        let body = serde_json::json!({ "path": p.path });
        text(
            self.send(self.http.post(self.url("/v1/specs")).json(&body))
                .await?,
        )
        .await
    }

    #[tool(
        description = "Read a spec's JSON form, or the part a JSON Pointer names; its paths are the ones edit patches"
    )]
    async fn get(&self, Parameters(p): Parameters<Get>) -> Reply {
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}"));
        let spec: Value = self
            .send(self.http.get(url))
            .await?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let pointer = p.pointer.unwrap_or_default();
        let part = spec
            .pointer(&pointer)
            .ok_or_else(|| format!("nothing at `{pointer}` in spec {}", p.id))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(
            part.to_string(),
        )]))
    }

    #[tool(
        description = "List every cell the spec renders, one JSON object per line, as render and export take them"
    )]
    async fn matrix(&self, Parameters(p): Parameters<Id>) -> Reply {
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}/matrix"));
        let cells: Vec<Value> = self
            .send(self.http.get(url))
            .await?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = cells.iter().map(Value::to_string).collect();
        Ok(CallToolResult::success(vec![ContentBlock::text(
            lines.join("\n"),
        )]))
    }

    #[tool(
        description = "Compare up to six design candidates. Return the cell, measured issues and a PNG for each in input order."
    )]
    async fn review(&self, Parameters(p): Parameters<Review>) -> Reply {
        if !(1..=6).contains(&p.cells.len()) {
            return Err("select one to six cells".into());
        }
        let id = validate_id(&p.id)?;
        let mut blocks = Vec::new();
        for cell in p.cells {
            let url = self.url(&format!("/v1/specs/{id}/snapshot"));
            let report: SnapshotBody = self
                .send(
                    self.http
                        .get(url)
                        .query(&cell)
                        .query(&[("issues_only", "true")]),
                )
                .await?
                .json()
                .await
                .map_err(|e| e.to_string())?;
            blocks.push(ContentBlock::text(format!(
                "{}\n{}",
                serde_json::json!(cell),
                report.text
            )));
            blocks.push(ContentBlock::image(report.png, "image/png"));
        }
        Ok(CallToolResult::success(blocks))
    }

    #[tool(description = "Write a valid spec into a directory with canonical formatting")]
    async fn save(&self, Parameters(p): Parameters<Save>) -> Reply {
        let id = validate_id(&p.id)?;
        let body = serde_json::json!({ "path": p.path });
        let url = self.url(&format!("/v1/specs/{id}/save"));
        text(self.send(self.http.post(url).json(&body)).await?).await
    }

    #[tool(description = "List every problem in a spec as `file:path: expected X, found Y`")]
    async fn validate(&self, Parameters(p): Parameters<Id>) -> Reply {
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}/validate"));
        text(self.send(self.http.get(url)).await?).await
    }

    #[tool(
        description = "Apply a JSON Patch to a spec; validate afterwards, since the result may be invalid"
    )]
    async fn edit(&self, Parameters(p): Parameters<Edit>) -> Reply {
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}"));
        self.send(self.http.patch(url).json(&p.patch)).await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(format!(
            "applied {} operations",
            p.patch.len()
        ))]))
    }

    #[tool(description = "Render one cell as a full-page PNG, its HTML, or a PDF written to `out`")]
    async fn render(&self, Parameters(p): Parameters<Render>) -> Reply {
        let query = Query {
            cell: &p.cell,
            format: p.format.as_ref(),
            level: None,
            crop: None,
            node: None,
            matching: None,
            match_variant: None,
            match_state: None,
            depth: None,
            issues_only: None,
        };
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}/render"));
        let reply = self.send(self.http.get(url).query(&query)).await?;
        if matches!(p.format, Some(Format::Html)) {
            return text(reply).await;
        }
        if matches!(p.format, Some(Format::Pdf)) {
            let out = p.out.ok_or("a pdf needs `out`, the file to write it to")?;
            let pdf = reply.bytes().await.map_err(|e| e.to_string())?;
            use std::io::Write;
            let mut file = std::fs::File::create_new(&out).map_err(|e| format!("{out}: {e}"))?;
            file.write_all(&pdf).map_err(|e| format!("{out}: {e}"))?;
            return Ok(CallToolResult::success(vec![ContentBlock::text(format!(
                "wrote {} bytes to {out}",
                pdf.len()
            ))]));
        }
        let png = reply.bytes().await.map_err(|e| e.to_string())?;
        Ok(CallToolResult::success(vec![ContentBlock::image(
            STANDARD.encode(png),
            "image/png",
        )]))
    }

    #[tool(
        description = "Export one cell's component tree at a level, ending with its measured contrast, overflow and overlap issues; scope it to a node's subtree, the nodes of a component (variant, state), a depth, or the issues alone to read only what a question needs"
    )]
    async fn export(&self, Parameters(p): Parameters<Export>) -> Reply {
        let query = Query {
            cell: &p.cell,
            format: None,
            level: p.level.as_deref(),
            crop: p.crop.as_deref(),
            node: p.node.as_deref(),
            matching: p.matching.as_deref(),
            match_variant: p.match_variant.as_deref(),
            match_state: p.match_state.as_deref(),
            depth: p.depth,
            issues_only: p.issues_only,
        };
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}/export"));
        let reply = self.send(self.http.get(url).query(&query)).await?;
        let body: ExportBody = reply.json().await.map_err(|e| e.to_string())?;
        let mut content = vec![ContentBlock::text(body.text)];
        content.extend(body.crop.map(|png| ContentBlock::image(png, "image/png")));
        Ok(CallToolResult::success(content))
    }

    #[tool(
        description = "Render one cell as a full-page PNG and export its component tree in the same page load, so an edit-then-look loop pays for navigation and fonts once; scope the export like `export`"
    )]
    async fn snapshot(&self, Parameters(p): Parameters<Snapshot>) -> Reply {
        let query = Query {
            cell: &p.cell,
            format: None,
            level: p.level.as_deref(),
            crop: p.crop.as_deref(),
            node: p.node.as_deref(),
            matching: p.matching.as_deref(),
            match_variant: p.match_variant.as_deref(),
            match_state: p.match_state.as_deref(),
            depth: p.depth,
            issues_only: p.issues_only,
        };
        let id = validate_id(&p.id)?;
        let url = self.url(&format!("/v1/specs/{id}/snapshot"));
        let reply = self.send(self.http.get(url).query(&query)).await?;
        let body: SnapshotBody = reply.json().await.map_err(|e| e.to_string())?;
        let mut content = vec![
            ContentBlock::image(body.png, "image/png"),
            ContentBlock::text(body.text),
        ];
        content.extend(body.crop.map(|png| ContentBlock::image(png, "image/png")));
        Ok(CallToolResult::success(content))
    }

    #[tool(
        description = "List what changed between two loaded specs, one `where.what: old -> new` per line"
    )]
    async fn diff(&self, Parameters(p): Parameters<Diff>) -> Reply {
        validate_id(&p.old)?;
        validate_id(&p.new)?;
        let reply = self
            .send(self.http.get(self.url("/v1/diff")).query(&p))
            .await?;
        let body: Value = reply.json().await.map_err(|e| e.to_string())?;
        let lines: Vec<&str> = body["changes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        Ok(CallToolResult::success(vec![ContentBlock::text(
            lines.join("\n"),
        )]))
    }
}

impl Renderwright {
    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.api)
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response, String> {
        let reply = request.send().await.map_err(|e| e.to_string())?;
        if reply.status().is_success() {
            return Ok(reply);
        }
        let status = reply.status();
        let raw = reply.text().await.unwrap_or_default();
        let body: Value = serde_json::from_str(&raw).unwrap_or_default();
        let errors: Vec<&str> = body["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if errors.is_empty() {
            let snippet: String = raw.chars().take(500).collect();
            Err(format!("{status}\n{snippet}"))
        } else {
            Err(format!("{status}\n{}", errors.join("\n")))
        }
    }
}

fn validate_id(id: &str) -> Result<&str, String> {
    if !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        Ok(id)
    } else {
        Err(format!("invalid spec id `{id}`"))
    }
}

async fn text(reply: Response) -> Reply {
    let body = reply.text().await.map_err(|e| e.to_string())?;
    Ok(CallToolResult::success(vec![ContentBlock::text(body)]))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api =
        std::env::var("RENDERWRIGHT_API").unwrap_or_else(|_| "http://127.0.0.1:8097".to_owned());
    let http = Client::builder()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()?;
    let server = Renderwright {
        api: api.trim_end_matches('/').to_owned(),
        http,
    };
    server
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}

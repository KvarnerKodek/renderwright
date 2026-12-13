use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, RequestBuilder, Response};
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
        let url = self.url(&format!("/v1/specs/{}", p.id));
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
        let url = self.url(&format!("/v1/specs/{}/matrix", p.id));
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
        let mut blocks = Vec::new();
        for cell in p.cells {
            let root = self.url(&format!("/v1/specs/{}", p.id));
            let report: ExportBody = self
                .send(
                    self.http
                        .get(format!("{root}/export"))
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
            let png = self
                .send(
                    self.http
                        .get(format!("{root}/render"))
                        .query(&cell)
                        .query(&[("format", "png")]),
                )
                .await?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;
            blocks.push(ContentBlock::image(STANDARD.encode(png), "image/png"));
        }
        Ok(CallToolResult::success(blocks))
    }

    #[tool(description = "Write a valid spec into a directory with canonical formatting")]
    async fn save(&self, Parameters(p): Parameters<Save>) -> Reply {
        let body = serde_json::json!({ "path": p.path });
        let url = self.url(&format!("/v1/specs/{}/save", p.id));
        text(self.send(self.http.post(url).json(&body)).await?).await
    }

    #[tool(description = "List every problem in a spec as `file:path: expected X, found Y`")]
    async fn validate(&self, Parameters(p): Parameters<Id>) -> Reply {
        let url = self.url(&format!("/v1/specs/{}/validate", p.id));
        text(self.send(self.http.get(url)).await?).await
    }

    #[tool(
        description = "Apply a JSON Patch to a spec; validate afterwards, since the result may be invalid"
    )]
    async fn edit(&self, Parameters(p): Parameters<Edit>) -> Reply {
        let url = self.url(&format!("/v1/specs/{}", p.id));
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
        let url = self.url(&format!("/v1/specs/{}/render", p.id));
        let reply = self.send(self.http.get(url).query(&query)).await?;
        if matches!(p.format, Some(Format::Html)) {
            return text(reply).await;
        }
        if matches!(p.format, Some(Format::Pdf)) {
            let out = p.out.ok_or("a pdf needs `out`, the file to write it to")?;
            let pdf = reply.bytes().await.map_err(|e| e.to_string())?;
            std::fs::write(&out, &pdf).map_err(|e| format!("{out}: {e}"))?;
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
        let url = self.url(&format!("/v1/specs/{}/export", p.id));
        let reply = self.send(self.http.get(url).query(&query)).await?;
        let body: ExportBody = reply.json().await.map_err(|e| e.to_string())?;
        let mut content = vec![ContentBlock::text(body.text)];
        content.extend(body.crop.map(|png| ContentBlock::image(png, "image/png")));
        Ok(CallToolResult::success(content))
    }

    #[tool(
        description = "List what changed between two loaded specs, one `where.what: old -> new` per line"
    )]
    async fn diff(&self, Parameters(p): Parameters<Diff>) -> Reply {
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
        let body: Value = reply.json().await.unwrap_or_default();
        let errors: Vec<&str> = body["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        Err(format!("{status}\n{}", errors.join("\n")))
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
    let server = Renderwright {
        api: api.trim_end_matches('/').to_owned(),
        http: Client::new(),
    };
    server
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}

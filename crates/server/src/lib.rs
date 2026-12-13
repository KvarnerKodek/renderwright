use std::collections::{HashMap, HashSet};
use std::io::{Cursor, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use axum::Json;
use axum::extract::{MatchedPath, Path as UrlPath, Query, Request, State};
use axum::http::{Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use renderwright_render::{
    Browser, BrowserError, Cell, FONTS, FONTS_PATH, Level, Scope, Target, Tree,
};
use renderwright_spec::{self as spec, Diagnostic, Manifest, Spec};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;
use tower_http::services::ServeDir;
use utoipa::openapi::OpenApi;
use utoipa::{IntoParams, OpenApi as _, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

pub struct Config {
    /// Every spec is loaded from and saved to a directory under this one.
    pub root: PathBuf,
    /// The headless shell renders use; without it render and export answer 503.
    pub chrome: Option<PathBuf>,
    /// A built viewer served at `/`.
    pub viewer: Option<PathBuf>,
    /// Whether POST /v1/specs/{id}/save may write to the root at all. Off by default: a
    /// public server has no business letting any visitor create files under its root.
    pub allow_save: bool,
}

/// Loaded specs kept at once; loading one more forgets the one least recently used.
pub const MAX_SPECS: u64 = 64;

/// A loaded spec, the tick of its last use, and its validation if it has run since the
/// spec last changed (`None` once an edit invalidates it).
struct CacheEntry {
    spec: Arc<Spec>,
    /// The directory it was loaded from, under the root.
    dir: PathBuf,
    used: u64,
    validated: Option<Arc<[Diagnostic]>>,
}

struct AppState {
    api: OpenApi,
    root: PathBuf,
    chrome: Option<PathBuf>,
    allow_save: bool,
    browser: Mutex<Option<Arc<Browser>>>,
    specs: RwLock<HashMap<String, CacheEntry>>,
    clock: AtomicU64,
    next: AtomicU64,
}

type Shared = State<Arc<AppState>>;

/// The /v1 router and the OpenAPI document generated from the same handlers.
pub fn app(config: Config) -> std::io::Result<axum::Router> {
    let root = config.root.canonicalize()?;
    let (router, api) = router().split_for_parts();
    let state = Arc::new(AppState {
        api,
        root,
        chrome: config.chrome,
        allow_save: config.allow_save,
        browser: Mutex::default(),
        specs: RwLock::default(),
        clock: AtomicU64::new(0),
        next: AtomicU64::new(1),
    });
    let app = documented_only(router, &state.api).with_state(state);
    Ok(match config.viewer {
        Some(dir) => app.fallback_service(ServeDir::new(dir)),
        None => app,
    })
}

/// Answers 404 for any route of `router` that `api` does not list.
pub fn documented_only<S: Clone + Send + Sync + 'static>(
    router: axum::Router<S>,
    api: &OpenApi,
) -> axum::Router<S> {
    let api = serde_json::to_value(api).expect("the document serialises");
    let listed: Arc<HashSet<(String, String)>> = Arc::new(
        api["paths"]
            .as_object()
            .into_iter()
            .flatten()
            .flat_map(|(path, item)| {
                item.as_object()
                    .into_iter()
                    .flatten()
                    .map(|(method, _)| (method.to_uppercase(), path.clone()))
            })
            .collect(),
    );
    router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let listed = listed.clone();
        async move {
            let method = match request.method() {
                &Method::HEAD => Method::GET,
                m => m.clone(),
            };
            let unlisted = request
                .extensions()
                .get::<MatchedPath>()
                .is_some_and(|p| !listed.contains(&(method.to_string(), p.as_str().to_owned())));
            if unlisted {
                StatusCode::NOT_FOUND.into_response()
            } else {
                next.run(request).await
            }
        }
    }))
}

#[derive(utoipa::OpenApi)]
#[openapi(info(
    title = "renderwright",
    version = "1",
    description = "Design specs: load, edit, validate, render, export, snapshot, diff and save"
))]
struct Document;

fn router() -> OpenApiRouter<Arc<AppState>> {
    let mut document = Document::openapi();
    document.info.license = None;
    OpenApiRouter::with_openapi(document)
        .routes(routes!(health))
        .routes(routes!(font))
        .routes(routes!(openapi_json))
        .routes(routes!(specs, load))
        .routes(routes!(get_spec, edit))
        .routes(routes!(validate))
        .routes(routes!(matrix))
        .routes(routes!(render))
        .routes(routes!(export))
        .routes(routes!(snapshot))
        .routes(routes!(save))
        .routes(routes!(diff))
        .routes(routes!(zip))
}

#[derive(Debug)]
pub struct ApiError(StatusCode, Vec<String>);

/// Every failure: the lines that explain it.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct Errors {
    pub errors: Vec<String>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(Errors { errors: self.1 })).into_response()
    }
}

fn fail(status: StatusCode, message: impl ToString) -> ApiError {
    ApiError(status, vec![message.to_string()])
}

impl From<spec::Error> for ApiError {
    fn from(e: spec::Error) -> Self {
        match e {
            spec::Error::Invalid(diagnostics) => ApiError(
                StatusCode::UNPROCESSABLE_ENTITY,
                diagnostics.iter().map(ToString::to_string).collect(),
            ),
            spec::Error::Io { ref source, .. } if source.kind() == ErrorKind::NotFound => {
                fail(StatusCode::NOT_FOUND, e)
            }
            e => fail(StatusCode::INTERNAL_SERVER_ERROR, e),
        }
    }
}

impl From<BrowserError> for ApiError {
    fn from(e: BrowserError) -> Self {
        match e {
            BrowserError::Spec(_) | BrowserError::NoNode(_) => fail(StatusCode::NOT_FOUND, e),
            e => fail(StatusCode::INTERNAL_SERVER_ERROR, e),
        }
    }
}

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Health {
    pub status: String,
}

#[utoipa::path(get, path = "/v1/health", responses((status = OK, body = Health)))]
async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".to_owned(),
    })
}

#[utoipa::path(get, path = "/v1/openapi.json", responses((status = OK, description = "This OpenAPI document", content_type = "application/json")))]
async fn openapi_json(state: Shared) -> Json<OpenApi> {
    Json(state.api.clone())
}

/// A directory relative to the configured root.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct Location {
    pub path: String,
}

#[utoipa::path(get, path = "/v1/fonts/{name}", params(("name" = String, Path)), responses(
    (status = OK, description = "A vendored font the rendered HTML uses", content_type = "font/woff2"),
    (status = NOT_FOUND, body = Errors),
))]
async fn font(UrlPath(name): UrlPath<String>) -> Result<Response> {
    let (_, bytes) = FONTS.iter().find(|(n, _)| *n == name).ok_or_else(|| {
        fail(
            StatusCode::NOT_FOUND,
            format!("no font `{name}` under {FONTS_PATH}"),
        )
    })?;
    Ok(([(header::CONTENT_TYPE, "font/woff2")], *bytes).into_response())
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Loaded {
    pub id: String,
    pub name: String,
}

/// A directory under the root holding a spec the server can open.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct SpecEntry {
    pub path: String,
    pub name: String,
}

const SKIP_DIRS: [&str; 3] = ["node_modules", "target", "dist"];

/// Every directory under `root` holding a `spec.yaml`, however deep, skipping dot- and build
/// directories, sorted by path.
fn list_specs(root: &Path) -> Vec<SpecEntry> {
    let mut found = Vec::new();
    scan(root, root, 8, &mut found);
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

fn scan(root: &Path, dir: &Path, depth: usize, found: &mut Vec<SpecEntry>) {
    if depth == 0 {
        return;
    }
    if dir
        .join(spec::MANIFEST)
        .symlink_metadata()
        .is_ok_and(|m| m.is_file())
        && let Ok(manifest) = spec::read_manifest(dir)
    {
        let path = dir
            .strip_prefix(root)
            .unwrap_or(dir)
            .to_string_lossy()
            .replace('\\', "/");
        found.push(SpecEntry {
            path,
            name: manifest.name,
        });
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SKIP_DIRS.contains(&name.as_ref()) {
            continue;
        }
        scan(root, &entry.path(), depth - 1, found);
    }
}

#[utoipa::path(get, path = "/v1/specs", responses(
    (status = OK, body = Vec<SpecEntry>, description = "Every spec the server can open, by its directory under the root"),
))]
async fn specs(state: Shared) -> Json<Vec<SpecEntry>> {
    Json(list_specs(&state.root))
}

#[utoipa::path(post, path = "/v1/specs", request_body = Location, responses(
    (status = CREATED, body = Loaded),
    (status = BAD_REQUEST, body = Errors, description = "The path is not under the root"),
    (status = FORBIDDEN, body = Errors, description = "Saving is disabled unless RENDERWRIGHT_ALLOW_SAVE is set"),
    (status = NOT_FOUND, body = Errors),
    (status = UNPROCESSABLE_ENTITY, body = Errors, description = "The spec is invalid"),
))]
async fn load(state: Shared, Json(at): Json<Location>) -> Result<(StatusCode, Json<Loaded>)> {
    let dir = inside(&state.root, &at.path)?;
    resolves_inside(&dir, &state.root, &dir.join(spec::MANIFEST))?;
    confine(&state.root, &dir, &spec::read_manifest(&dir)?)?;
    let spec = spec::load(&dir)?;
    let id = state.next.fetch_add(1, Ordering::Relaxed).to_string();
    let name = spec.name.clone();
    let mut specs = state.specs.write().unwrap();
    if specs.len() as u64 >= MAX_SPECS
        && let Some(stale) = specs
            .iter()
            .min_by_key(|(_, entry)| entry.used)
            .map(|(k, _)| k.clone())
    {
        specs.remove(&stale);
    }
    specs.insert(
        id.clone(),
        CacheEntry {
            spec: Arc::new(spec),
            dir,
            used: state.tick(),
            validated: None,
        },
    );
    drop(specs);
    Ok((StatusCode::CREATED, Json(Loaded { id, name })))
}

#[utoipa::path(get, path = "/v1/specs/{id}", params(("id" = String, Path)), responses(
    (status = OK, body = Value, description = "The spec's JSON form: name, breakpoints, themes (DTCG token groups, each already layered over `base`), components and screens"),
    (status = NOT_FOUND, body = Errors),
))]
async fn get_spec(state: Shared, UrlPath(id): UrlPath<String>) -> Result<Json<Value>> {
    let spec = find(&state, &id)?;
    Ok(Json(spec_json(&spec)))
}

/// A spec's JSON form, with every theme already layered over `base` the way render and
/// validate see it, so a consumer (the viewer's scope sidebar) never has to merge it itself.
fn spec_json(spec: &Spec) -> Value {
    let mut value = serde_json::to_value(spec).expect("a spec serialises");
    let themes = value["themes"]
        .as_object_mut()
        .expect("themes is an object");
    for name in spec.themes.keys() {
        let merged = spec
            .theme(name)
            .expect("every theme name in themes.keys() resolves");
        themes[name] = serde_json::to_value(&*merged).expect("a token group serialises");
    }
    value
}

/// No JSON Pointer in a patch may nest this deep: a value this far down costs nothing to
/// reject by its path alone, before it is ever built, serialised or dropped — all of which
/// walk a `Value` tree recursively and can overflow the stack on one built deeper than this.
const MAX_PATCH_DEPTH: usize = 64;
const MAX_PATCH_OPS: usize = 256;

/// No spec may grow past this many bytes of JSON: without a cap, a client can PATCH a cached
/// spec past any size the 2 MB per-request body limit alone would suggest.
const MAX_SPEC_BYTES: usize = 8 * 1024 * 1024;

fn value_depth(v: &Value, limit: usize) -> usize {
    fn walk(v: &Value, depth: usize, limit: usize) -> usize {
        if depth > limit {
            return depth;
        }
        match v {
            Value::Array(items) => items
                .iter()
                .map(|i| walk(i, depth + 1, limit))
                .max()
                .unwrap_or(depth),
            Value::Object(map) => map
                .values()
                .map(|i| walk(i, depth + 1, limit))
                .max()
                .unwrap_or(depth),
            _ => depth,
        }
    }
    walk(v, 0, limit)
}

/// The deepest `path`/`from` pointer the patch names, in segments.
fn patch_depth(patch: &json_patch::Patch) -> usize {
    patch
        .iter()
        .map(|op| match op {
            json_patch::PatchOperation::Add(o) => o.path.count(),
            json_patch::PatchOperation::Remove(o) => o.path.count(),
            json_patch::PatchOperation::Replace(o) => o.path.count(),
            json_patch::PatchOperation::Move(o) => o.from.count().max(o.path.count()),
            json_patch::PatchOperation::Copy(o) => o.from.count().max(o.path.count()),
            json_patch::PatchOperation::Test(o) => o.path.count(),
        })
        .max()
        .unwrap_or(0)
}

#[utoipa::path(patch, path = "/v1/specs/{id}", params(("id" = String, Path)), request_body(content = Vec<Value>, description = "An RFC 6902 JSON Patch over the spec's JSON form"), responses(
    (status = OK, body = Value, description = "The edited spec; it may still fail validation"),
    (status = NOT_FOUND, body = Errors),
    (status = UNPROCESSABLE_ENTITY, body = Errors, description = "The patch does not apply or breaks the spec's structure"),
))]
async fn edit(
    state: Shared,
    UrlPath(id): UrlPath<String>,
    Json(patch): Json<json_patch::Patch>,
) -> Result<Json<Value>> {
    if patch.len() > MAX_PATCH_OPS {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("a patch may carry at most {MAX_PATCH_OPS} operations"),
        ));
    }
    if patch_depth(&patch) > MAX_PATCH_DEPTH {
        return Err(fail(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("a patch path may nest at most {MAX_PATCH_DEPTH} levels deep"),
        ));
    }
    let current = find(&state, &id)?;
    let mut value = serde_json::to_value(&*current).expect("a spec serialises");
    for op in patch.0 {
        let single = json_patch::Patch(vec![op]);
        json_patch::patch(&mut value, &single)
            .map_err(|e| fail(StatusCode::UNPROCESSABLE_ENTITY, e))?;
        if value_depth(&value, MAX_PATCH_DEPTH) > MAX_PATCH_DEPTH {
            return Err(fail(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("a spec may nest at most {MAX_PATCH_DEPTH} levels deep"),
            ));
        }
        let encoded_len = serde_json::to_vec(&value)
            .map_err(|e| fail(StatusCode::UNPROCESSABLE_ENTITY, e))?
            .len();
        if encoded_len > MAX_SPEC_BYTES {
            return Err(fail(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("a spec may not grow past {MAX_SPEC_BYTES} bytes of JSON"),
            ));
        }
    }
    let updated = Arc::new(spec::from_value(value.clone())?);
    let tick = state.tick();
    let mut specs = state.specs.write().unwrap_or_else(|e| e.into_inner());
    let entry = specs
        .get_mut(&id)
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, format!("no spec `{id}`")))?;
    entry.used = tick;
    entry.spec = updated;
    entry.validated = None;
    Ok(Json(value))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Validation {
    pub valid: bool,
    /// One `file:path: expected X, found Y` per problem.
    pub errors: Vec<String>,
}

#[utoipa::path(get, path = "/v1/specs/{id}/validate", params(("id" = String, Path)), responses(
    (status = OK, body = Validation),
    (status = NOT_FOUND, body = Errors),
))]
async fn validate(state: Shared, UrlPath(id): UrlPath<String>) -> Result<Json<Validation>> {
    let errors: Vec<String> = spec::validate(&*find(&state, &id)?)
        .iter()
        .map(ToString::to_string)
        .collect();
    Ok(Json(Validation {
        valid: errors.is_empty(),
        errors,
    }))
}

/// One render: a screen, or a component in a variant and state, at a breakpoint in a theme.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CellRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub breakpoint: String,
    pub theme: String,
}

impl CellRef {
    fn cell(self) -> Result<Cell> {
        let target = match (self.screen, self.component) {
            (Some(name), None) if self.variant.is_none() && self.state.is_none() => {
                Target::Screen(name)
            }
            (None, Some(name)) => Target::Component {
                name,
                variant: self.variant,
                state: self.state,
            },
            _ => {
                return Err(fail(
                    StatusCode::BAD_REQUEST,
                    "expected either screen, or component with an optional variant and state",
                ));
            }
        };
        Ok(Cell {
            target,
            breakpoint: self.breakpoint,
            theme: self.theme,
        })
    }
}

impl From<Cell> for CellRef {
    fn from(cell: Cell) -> Self {
        let mut out = CellRef {
            breakpoint: cell.breakpoint,
            theme: cell.theme,
            ..CellRef::default()
        };
        match cell.target {
            Target::Screen(name) => out.screen = Some(name),
            Target::Component {
                name,
                variant,
                state,
            } => {
                out.component = Some(name);
                out.variant = variant;
                out.state = state;
            }
        }
        out
    }
}

#[utoipa::path(get, path = "/v1/specs/{id}/matrix", params(("id" = String, Path)), responses(
    (status = OK, body = Vec<CellRef>, description = "Every cell the spec renders"),
    (status = NOT_FOUND, body = Errors),
))]
async fn matrix(state: Shared, UrlPath(id): UrlPath<String>) -> Result<Json<Vec<CellRef>>> {
    let spec = find(&state, &id)?;
    Ok(Json(
        renderwright_render::matrix(&spec)
            .into_iter()
            .map(CellRef::from)
            .collect(),
    ))
}

#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Png,
    Html,
    Pdf,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RenderQuery {
    #[serde(default)]
    pub format: Format,
}

#[utoipa::path(get, path = "/v1/specs/{id}/render", params(("id" = String, Path), CellRef, RenderQuery), responses(
    (status = OK, description = "A full-page PNG, the page's HTML with format=html, or its PDF with format=pdf", content(
        (Vec<u8> = "image/png"),
        (String = "text/html"),
        (Vec<u8> = "application/pdf"),
    )),
    (status = BAD_REQUEST, body = Errors),
    (status = NOT_FOUND, body = Errors),
    (status = UNPROCESSABLE_ENTITY, body = Errors, description = "The spec is invalid"),
    (status = SERVICE_UNAVAILABLE, body = Errors, description = "No browser is configured"),
))]
async fn render(
    state: Shared,
    UrlPath(id): UrlPath<String>,
    Query(cell): Query<CellRef>,
    Query(query): Query<RenderQuery>,
) -> Result<Response> {
    let spec = valid(&state, &id)?;
    let cell = cell.cell()?;
    Ok(match query.format {
        Format::Html => {
            let html = renderwright_render::html(&spec, &cell)
                .map_err(|e| fail(StatusCode::NOT_FOUND, e))?;
            let html = renderwright_render::document(&html);
            (
                [
                    (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                    (
                        header::CONTENT_SECURITY_POLICY,
                        "default-src 'none'; style-src 'unsafe-inline'; font-src 'self'; img-src data:; sandbox",
                    ),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                ],
                html,
            )
                .into_response()
        }
        Format::Png => {
            let (spec, cell) = (&spec, &cell);
            let shot = with_browser(&state, |b| async move { b.render(spec, cell).await }).await?;
            ([(header::CONTENT_TYPE, "image/png")], shot.png).into_response()
        }
        Format::Pdf => {
            let (spec, cell) = (&spec, &cell);
            let pdf = with_browser(&state, |b| async move { b.pdf(spec, cell).await }).await?;
            ([(header::CONTENT_TYPE, "application/pdf")], pdf).into_response()
        }
    })
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ExportQuery {
    /// L0 outline, L1 adds layout, tokens and state, L2 adds boxes.
    #[serde(default = "l0")]
    #[param(value_type = String, example = "L1")]
    pub level: Level,
    /// A node id whose PNG to include.
    pub crop: Option<String>,
    /// Only the subtree of the node with this id.
    pub node: Option<String>,
    /// Only the nodes whose component or primitive this is, each with its subtree.
    #[serde(rename = "match")]
    #[param(rename = "match")]
    pub matching: Option<String>,
    /// With `match`, only the matches in this variant.
    pub match_variant: Option<String>,
    /// With `match`, only the matches in this state.
    pub match_state: Option<String>,
    /// Only this many levels of nodes; a node with hidden children ends in `+N`.
    pub depth: Option<usize>,
    /// Only the measured issues.
    #[serde(default)]
    pub issues_only: bool,
}

fn l0() -> Level {
    Level::L0
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ExportBody {
    /// The compact outline of the requested scope, ending with its measured issues.
    pub text: String,
    /// One `label: issue` per measured issue in the scope.
    pub issues: Vec<String>,
    /// The base64 PNG of the node named by `crop`.
    pub crop: Option<String>,
}

#[utoipa::path(get, path = "/v1/specs/{id}/export", params(("id" = String, Path), CellRef, ExportQuery), responses(
    (status = OK, body = ExportBody),
    (status = BAD_REQUEST, body = Errors),
    (status = NOT_FOUND, body = Errors),
    (status = UNPROCESSABLE_ENTITY, body = Errors, description = "The spec is invalid"),
    (status = SERVICE_UNAVAILABLE, body = Errors, description = "No browser is configured"),
))]
async fn export(
    state: Shared,
    UrlPath(id): UrlPath<String>,
    Query(cell): Query<CellRef>,
    Query(query): Query<ExportQuery>,
) -> Result<Json<ExportBody>> {
    let spec = valid(&state, &id)?;
    let cell = cell.cell()?;
    let (spec, cell, crop) = (&spec, &cell, query.crop.as_deref());
    let export = with_browser(&state, |b| async move { b.export(spec, cell, crop).await }).await?;
    let (text, issues) = outline(&export.tree, query)?;
    Ok(Json(ExportBody {
        text,
        issues,
        crop: export.crop.map(|png| STANDARD.encode(png)),
    }))
}

/// The compact outline `query` asks for, plus its issues, from one exported tree.
fn outline(tree: &Tree, query: ExportQuery) -> Result<(String, Vec<String>)> {
    let scope = Scope {
        node: query.node,
        component: query.matching,
        variant: query.match_variant,
        state: query.match_state,
        depth: query.depth,
        issues_only: query.issues_only,
    };
    let missing = || BrowserError::NoNode(scope.node.clone().unwrap_or_default());
    let text = tree.outline(query.level, &scope).ok_or_else(missing)?;
    let issues = renderwright_render::issues(tree.roots(&scope).ok_or_else(missing)?)
        .into_iter()
        .map(|(node, issue)| format!("{}: {issue}", node.label()))
        .collect();
    Ok((text, issues))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SnapshotBody {
    /// The base64 PNG of the full cell, from the same page load the outline below was walked on.
    pub png: String,
    /// The compact outline of the requested scope, ending with its measured issues.
    pub text: String,
    /// One `label: issue` per measured issue in the scope.
    pub issues: Vec<String>,
    /// The base64 PNG of the node named by `crop`.
    pub crop: Option<String>,
}

#[utoipa::path(get, path = "/v1/specs/{id}/snapshot", params(("id" = String, Path), CellRef, ExportQuery), responses(
    (status = OK, body = SnapshotBody, description = "The render and the export of one cell, from one page load"),
    (status = BAD_REQUEST, body = Errors),
    (status = NOT_FOUND, body = Errors),
    (status = UNPROCESSABLE_ENTITY, body = Errors, description = "The spec is invalid"),
    (status = SERVICE_UNAVAILABLE, body = Errors, description = "No browser is configured"),
))]
async fn snapshot(
    state: Shared,
    UrlPath(id): UrlPath<String>,
    Query(cell): Query<CellRef>,
    Query(query): Query<ExportQuery>,
) -> Result<Json<SnapshotBody>> {
    let spec = valid(&state, &id)?;
    let cell = cell.cell()?;
    let (spec, cell, crop) = (&spec, &cell, query.crop.as_deref());
    let snapshot = with_browser(
        &state,
        |b| async move { b.snapshot(spec, cell, crop).await },
    )
    .await?;
    let (text, issues) = outline(&snapshot.tree, query)?;
    Ok(Json(SnapshotBody {
        png: STANDARD.encode(snapshot.shot.png),
        text,
        issues,
        crop: snapshot.crop.map(|png| STANDARD.encode(png)),
    }))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Saved {
    /// The directory written, relative to the root.
    pub path: String,
}

#[utoipa::path(post, path = "/v1/specs/{id}/save", params(("id" = String, Path)), request_body = Location, responses(
    (status = OK, body = Saved),
    (status = BAD_REQUEST, body = Errors, description = "The path is not under the root"),
    (status = NOT_FOUND, body = Errors),
    (status = UNPROCESSABLE_ENTITY, body = Errors, description = "The spec is invalid"),
))]
async fn save(
    state: Shared,
    UrlPath(id): UrlPath<String>,
    Json(at): Json<Location>,
) -> Result<Json<Saved>> {
    if !state.allow_save {
        return Err(fail(
            StatusCode::FORBIDDEN,
            "save is off: set RENDERWRIGHT_ALLOW_SAVE",
        ));
    }
    let spec = valid(&state, &id)?;
    let dir = inside(&state.root, &at.path)?;
    confine(&state.root, &dir, &Manifest::from(&*spec))?;
    spec::save(&spec, &dir)?;
    Ok(Json(Saved { path: at.path }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DiffQuery {
    /// The id of the spec before.
    pub old: String,
    /// The id of the spec after.
    pub new: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct DiffBody {
    /// One `where.what: old -> new` per change.
    pub changes: Vec<String>,
}

#[utoipa::path(get, path = "/v1/diff", params(DiffQuery), responses(
    (status = OK, body = DiffBody),
    (status = NOT_FOUND, body = Errors),
))]
async fn diff(state: Shared, Query(q): Query<DiffQuery>) -> Result<Json<DiffBody>> {
    let (old, new) = (find(&state, &q.old)?, find(&state, &q.new)?);
    Ok(Json(DiffBody {
        changes: spec::diff(&old, &new),
    }))
}

#[utoipa::path(get, path = "/v1/specs/{id}/zip", params(("id" = String, Path)), responses(
    (status = OK, description = "The spec's directory, zipped", content_type = "application/zip"),
    (status = BAD_REQUEST, body = Errors, description = "A spec file links outside the root"),
    (status = NOT_FOUND, body = Errors),
))]
async fn zip(state: Shared, UrlPath(id): UrlPath<String>) -> Result<Response> {
    let (_spec, dir) = find_dir(&state, &id)?;
    let root = state.root.clone();
    let bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
        resolves_inside(&dir, &root, &dir.join(spec::MANIFEST))?;
        let manifest = spec::read_manifest(&dir)?;
        confine(&root, &dir, &manifest)?;
        let mut buffer = Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut total_bytes: usize = 0;
        for file in spec::inputs(&manifest) {
            let path = dir.join(&file);
            resolves_inside(&dir, &root, &path)?;
            let meta = std::fs::symlink_metadata(&path).map_err(|source| spec::Error::Io {
                path: path.clone(),
                source,
            })?;
            if !meta.is_file() || meta.len() as usize > MAX_SPEC_BYTES {
                return Err(fail(
                    StatusCode::BAD_REQUEST,
                    "spec file is not a bounded regular file",
                ));
            }
            let bytes = std::fs::read(&path).map_err(|source| spec::Error::Io {
                path: path.clone(),
                source,
            })?;
            total_bytes = total_bytes.saturating_add(bytes.len());
            if total_bytes > MAX_SPEC_BYTES * 2 {
                return Err(fail(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "spec archive exceeds size limit",
                ));
            }
            let name = file.to_string_lossy().replace('\\', "/");
            writer
                .start_file(name, options)
                .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, e))?;
            std::io::Write::write_all(&mut writer, &bytes)
                .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, e))?;
        }
        writer
            .finish()
            .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, e))?;
        Ok(buffer.into_inner())
    })
    .await
    .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, e))??;
    Ok(([(header::CONTENT_TYPE, "application/zip")], bytes).into_response())
}

fn find(state: &AppState, id: &str) -> Result<Arc<Spec>> {
    let tick = state.tick();
    let mut specs = state.specs.write().unwrap_or_else(|e| e.into_inner());
    let entry = specs
        .get_mut(id)
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, format!("no spec `{id}`")))?;
    entry.used = tick;
    Ok(entry.spec.clone())
}

/// `find`, plus the directory the spec was loaded from.
fn find_dir(state: &AppState, id: &str) -> Result<(Arc<Spec>, PathBuf)> {
    let tick = state.tick();
    let mut specs = state.specs.write().unwrap_or_else(|e| e.into_inner());
    let entry = specs
        .get_mut(id)
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, format!("no spec `{id}`")))?;
    entry.used = tick;
    Ok((entry.spec.clone(), entry.dir.clone()))
}

impl AppState {
    fn tick(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::Relaxed)
    }
}

/// The spec, validated: cached from the last validation since its last edit, or run fresh.
fn valid(state: &AppState, id: &str) -> Result<Arc<Spec>> {
    let tick = state.tick();
    let mut specs = state.specs.write().unwrap();
    let entry = specs
        .get_mut(id)
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, format!("no spec `{id}`")))?;
    entry.used = tick;
    if let Some(diagnostics) = &entry.validated {
        let diagnostics = diagnostics.clone();
        let spec = entry.spec.clone();
        drop(specs);
        return if diagnostics.is_empty() {
            Ok(spec)
        } else {
            Err(spec::Error::Invalid(diagnostics.to_vec()).into())
        };
    }
    let spec = entry.spec.clone();
    drop(specs);

    let diagnostics: Arc<[Diagnostic]> = spec::validate(&spec).into();

    let mut specs = state.specs.write().unwrap();
    if let Some(entry) = specs.get_mut(id)
        && Arc::ptr_eq(&entry.spec, &spec)
    {
        entry.validated = Some(diagnostics.clone());
    }
    drop(specs);

    if diagnostics.is_empty() {
        Ok(spec)
    } else {
        Err(spec::Error::Invalid(diagnostics.to_vec()).into())
    }
}

async fn browser(state: &AppState) -> Result<Arc<Browser>> {
    let chrome = state.chrome.as_ref().ok_or_else(|| {
        fail(
            StatusCode::SERVICE_UNAVAILABLE,
            "no browser: set RENDERWRIGHT_CHROME",
        )
    })?;
    let mut slot = state.browser.lock().await;
    if let Some(browser) = slot.as_ref().filter(|b| b.is_alive()) {
        return Ok(browser.clone());
    }
    let browser = Arc::new(Browser::launch(chrome).await?);
    *slot = Some(browser.clone());
    Ok(browser)
}

/// Runs `job` on the browser, relaunching it and running `job` again once when the browser was lost.
async fn with_browser<T, F, Fut>(state: &AppState, job: F) -> Result<T>
where
    F: Fn(Arc<Browser>) -> Fut,
    Fut: Future<Output = std::result::Result<T, BrowserError>>,
{
    let first = browser(state).await?;
    match job(first.clone()).await {
        Err(e) if e.lost_browser() || !first.is_alive() => {
            let mut slot = state.browser.lock().await;
            if slot.as_ref().is_some_and(|b| Arc::ptr_eq(b, &first)) {
                *slot = None;
            }
            drop(slot);
            Ok(job(browser(state).await?).await?)
        }
        done => Ok(done?),
    }
}

/// `path` under `root`, refusing anything that is absolute, climbs out, or resolves outside it.
fn inside(root: &Path, path: &str) -> Result<PathBuf> {
    let relative = Path::new(path);
    let hidden =
        |c: &Component| matches!(c, Component::Normal(n) if n.to_string_lossy().starts_with('.'));
    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir) && !hidden(&c))
    {
        return Err(outside(path));
    }
    let dir = root.join(relative);
    resolves_inside(root, root, &dir)?;
    Ok(dir)
}

/// Refuses a spec whose files resolve outside its own `dir` through a link — a spec's files
/// must stay confined to the directory it was opened from, not merely somewhere under `root`
/// (which in the preview is the whole home directory). Errors still show paths relative to
/// `root`, the boundary a person reading them knows.
fn confine(root: &Path, dir: &Path, manifest: &Manifest) -> Result<()> {
    let files = ["tokens", "components", "screens"]
        .into_iter()
        .map(PathBuf::from)
        .chain(spec::inputs(manifest));
    for file in files {
        resolves_inside(dir, root, &dir.join(file))?;
    }
    Ok(())
}

/// Refuses `path` unless it resolves inside `check`, following any symlink on the way.
/// `display_root` is only for the error message, so a check scoped to a spec's own `dir`
/// still reports paths relative to the server's whole root.
fn resolves_inside(check: &Path, display_root: &Path, path: &Path) -> Result<()> {
    let shown = || {
        path.strip_prefix(display_root)
            .unwrap_or(path)
            .display()
            .to_string()
    };
    let real_check = real_prefix(check);
    let existing = path
        .ancestors()
        .find(|p| p.symlink_metadata().is_ok())
        .expect("the root exists");
    match existing.canonicalize() {
        Ok(real) if real.starts_with(&real_check) => Ok(()),
        _ => Err(outside(&shown())),
    }
}

/// `path`'s nearest existing ancestor, canonicalized — `path` itself when it is canonical
/// already (an always-existing root), or when it and everything under it is still to be
/// created, in which case nothing below it can yet be a symlink to resolve.
fn real_prefix(path: &Path) -> PathBuf {
    let existing = path
        .ancestors()
        .find(|p| p.symlink_metadata().is_ok())
        .expect("the root exists");
    existing
        .canonicalize()
        .unwrap_or_else(|_| existing.to_path_buf())
}

fn outside(path: &str) -> ApiError {
    fail(
        StatusCode::BAD_REQUEST,
        format!("`{path}` is not a directory under the root"),
    )
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    fn minimal() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal")
    }

    fn state() -> AppState {
        let (_, api) = router().split_for_parts();
        AppState {
            api,
            root: minimal(),
            chrome: None,
            allow_save: false,
            browser: Mutex::default(),
            specs: RwLock::default(),
            clock: AtomicU64::new(0),
            next: AtomicU64::new(1),
        }
    }

    #[test]
    fn valid_reuses_cached_diagnostics_until_the_spec_is_edited() {
        let state = state();
        let spec = spec::load(&minimal()).unwrap();
        state.specs.write().unwrap().insert(
            "1".to_string(),
            CacheEntry {
                spec: Arc::new(spec.clone()),
                dir: minimal(),
                used: 0,
                validated: None,
            },
        );

        valid(&state, "1").unwrap();
        let first = state.specs.read().unwrap()["1"].validated.clone().unwrap();
        valid(&state, "1").unwrap();
        let second = state.specs.read().unwrap()["1"].validated.clone().unwrap();
        assert!(
            Arc::ptr_eq(&first, &second),
            "an unedited spec must be served from the cached validation, not revalidated"
        );

        let mut specs = state.specs.write().unwrap();
        let entry = specs.get_mut("1").unwrap();
        entry.spec = Arc::new(spec);
        entry.validated = None;
        drop(specs);

        valid(&state, "1").unwrap();
        let third = state.specs.read().unwrap()["1"].validated.clone().unwrap();
        assert!(
            !Arc::ptr_eq(&first, &third),
            "an edit must force the spec to be revalidated"
        );
    }
}

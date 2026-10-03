use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chromiumoxide::cdp::browser_protocol::emulation::{
    MediaFeature, SetDeviceMetricsOverrideParams, SetEmulatedMediaParams,
};
use chromiumoxide::cdp::browser_protocol::fetch::{self, EventRequestPaused, FailRequestParams};
use chromiumoxide::cdp::browser_protocol::network::{ErrorReason, SetCacheDisabledParams};
use chromiumoxide::cdp::browser_protocol::page::{CaptureScreenshotParams, Viewport};
use chromiumoxide::error::CdpError;
use chromiumoxide::listeners::EventStream;
use chromiumoxide::{BrowserConfig, Page};
use futures::StreamExt;
use renderwright_spec::Spec;
use tokio::task::JoinHandle;

use crate::export::{self, Export, Tree, TreeNode};
use crate::matrix::Cell;

/// The longest one screen may take to render after a spec change, on the machine in PERFORMANCE.md.
pub const RENDER_BUDGET: Duration = Duration::from_secs(3);

/// Where the vendored fonts are served for the public HTML export; the browser's own render
/// inlines them as data URIs instead, so it never makes that request.
pub const FONTS_PATH: &str = "/v1/fonts/";

/// The vendored fonts, served under FONTS_PATH for the public HTML export.
pub const FONTS: &[(&str, &[u8])] = &[
    ("Inter.woff2", include_bytes!("../fonts/Inter.woff2")),
    ("Geist.woff2", include_bytes!("../fonts/Inter.woff2")),
    (
        "JetBrainsMono.woff2",
        include_bytes!("../fonts/JetBrainsMono.woff2"),
    ),
    (
        "GeistMono.woff2",
        include_bytes!("../fonts/JetBrainsMono.woff2"),
    ),
];

const PAGE_CSS_TAIL: &str = "\
html{font-family:\"Inter\",sans-serif;scrollbar-width:none}
::-webkit-scrollbar{display:none}
*,::before,::after{animation:none!important;transition:none!important;caret-color:transparent!important;scroll-behavior:auto!important}
";

const PAGE_CSS: &str = "\
@font-face{font-family:\"Inter\";font-style:normal;font-weight:100 900;font-display:block;src:url(/v1/fonts/Inter.woff2) format(\"woff2\")}
@font-face{font-family:\"JetBrains Mono\";font-style:normal;font-weight:100 800;font-display:block;src:url(/v1/fonts/JetBrainsMono.woff2) format(\"woff2\")}
@font-face{font-family:\"Geist\";font-style:normal;font-weight:100 900;font-display:block;src:url(/v1/fonts/Geist.woff2) format(\"woff2\")}
@font-face{font-family:\"Geist Mono\";font-style:normal;font-weight:100 800;font-display:block;src:url(/v1/fonts/GeistMono.woff2) format(\"woff2\")}
";

/// The page stylesheet the browser renders with, with the vendored fonts inlined as data URIs
/// so loading them never makes a network request a render would have to wait on.
static INLINE_PAGE_CSS: LazyLock<String> = LazyLock::new(|| {
    let data_uri = |bytes: &[u8]| STANDARD.encode(bytes);
    format!(
        "@font-face{{font-family:\"Inter\";font-style:normal;font-weight:100 900;font-display:block;src:url(data:font/woff2;base64,{}) format(\"woff2\")}}\n\
         @font-face{{font-family:\"JetBrains Mono\";font-style:normal;font-weight:100 800;font-display:block;src:url(data:font/woff2;base64,{}) format(\"woff2\")}}\n\
         @font-face{{font-family:\"Geist\";font-style:normal;font-weight:100 900;font-display:block;src:url(data:font/woff2;base64,{}) format(\"woff2\")}}\n\
         @font-face{{font-family:\"Geist Mono\";font-style:normal;font-weight:100 800;font-display:block;src:url(data:font/woff2;base64,{}) format(\"woff2\")}}\n",
        data_uri(FONTS[0].1),
        data_uri(FONTS[2].1),
        data_uri(FONTS[1].1),
        data_uri(FONTS[3].1),
    )
});

/// How many idle pages a process keeps pooled; any more are closed on checkin rather than kept
/// open (and listening for Fetch events) for a server's whole lifetime.
const MAX_IDLE_PAGES: usize = 2;

const ARGS: &[&str] = &[
    "--force-device-scale-factor=1",
    "--force-color-profile=srgb",
    "--disable-lcd-text",
    "--font-render-hinting=none",
    "--disable-gpu",
    "--disable-skia-runtime-opts",
    "--disable-partial-raster",
    "--disable-threaded-animation",
    "--disable-threaded-scrolling",
    "--disable-checker-imaging",
    "--host-resolver-rules=MAP * ~NOTFOUND",
];

#[derive(Debug, thiserror::Error)]
pub enum BrowserError {
    #[error(transparent)]
    Spec(#[from] crate::Error),
    #[error("cannot launch {0}: {1}")]
    Launch(PathBuf, String),
    #[error(transparent)]
    Cdp(#[from] CdpError),
    #[error("no node with id `{0}` in the render")]
    NoNode(String),
}

impl BrowserError {
    /// True when the connection to the browser failed, as it does after its process died.
    pub fn lost_browser(&self) -> bool {
        matches!(
            self,
            Self::Cdp(
                CdpError::Ws(_)
                    | CdpError::Io(_)
                    | CdpError::NoResponse
                    | CdpError::ChannelSendError(_)
            )
        )
    }
}

/// One request the page made; every request is blocked, since the document and the vendored
/// fonts are written straight into the page and nothing else should reach the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub png: Vec<u8>,
    pub requests: Vec<Request>,
}

/// Timings for one [`Snapshot`], in milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct StepTimes {
    /// Opening the page, navigating to the document and waiting for `document.fonts.ready`.
    pub open_ms: f64,
    pub screenshot_ms: f64,
    /// Walking the page for its semantic tree.
    pub export_ms: f64,
}

/// A render of one matrix cell and its semantic tree, both taken from one page load.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub shot: Shot,
    pub tree: Tree,
    pub times: StepTimes,
    /// A PNG of the node named by `crop`, when one was requested.
    pub crop: Option<Vec<u8>>,
}

/// The standalone HTML document for `html`, linking the vendored fonts at [`FONTS_PATH`] and
/// freezing motion: what the `format=html` API serves for an arbitrary client to load.
pub fn document(html: &str) -> String {
    styled(html, PAGE_CSS)
}

/// The document the browser itself renders: `html` with the vendored fonts inlined as data URIs,
/// so opening it never makes the render wait on a network request for them.
fn rendered(html: &str) -> String {
    styled(html, &INLINE_PAGE_CSS)
}

fn styled(html: &str, css: &str) -> String {
    let style = format!("<style>\n{css}{PAGE_CSS_TAIL}</style>\n");
    match html.find("</head>") {
        Some(at) => format!("{}{style}{}", &html[..at], &html[at..]),
        None => style + html,
    }
}

/// A page kept open between renders, with the requests its single, persistent interception
/// listener has observed since it was last drained.
struct Pooled {
    page: Page,
    process: Arc<Process>,
    requests: Arc<Mutex<Vec<Request>>>,
    listener: JoinHandle<()>,
}

impl Drop for Pooled {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

/// One headless browser process and how many pages it has open.
struct Process {
    browser: chromiumoxide::Browser,
    events: JoinHandle<()>,
    profile: PathBuf,
    /// The chrome process's own pid, found by its unique `--user-data-dir` once it is
    /// running: chromiumoxide does not expose it, and we need it to sweep up the zygote and
    /// renderer children a plain `kill_on_drop` on the main process alone leaves behind.
    pid: Option<u32>,
    pages: AtomicUsize,
}

impl Process {
    async fn launch(chrome: &Path) -> Result<Self, BrowserError> {
        static LAUNCHES: AtomicUsize = AtomicUsize::new(0);
        let profile = std::env::temp_dir().join(format!(
            "renderwright-{}-{}",
            std::process::id(),
            LAUNCHES.fetch_add(1, Ordering::Relaxed)
        ));
        let config = BrowserConfig::builder()
            .chrome_executable(chrome)
            .user_data_dir(&profile)
            .no_sandbox()
            .viewport(None)
            .args(ARGS.iter().copied())
            .build()
            .map_err(|e| BrowserError::Launch(chrome.to_owned(), e))?;
        let (browser, mut handler) = chromiumoxide::Browser::launch(config)
            .await
            .map_err(|e| BrowserError::Launch(chrome.to_owned(), e.to_string()))?;
        let events = tokio::spawn(async move { while let Some(Ok(())) = handler.next().await {} });
        let pid = pid_by_marker(&profile.to_string_lossy());
        Ok(Self {
            browser,
            events,
            profile,
            pid,
            pages: AtomicUsize::new(0),
        })
    }

    async fn close(mut self) {
        let _ = self.browser.close().await;
        let _ = self.browser.wait().await;
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.events.abort();
        if let Some(pid) = self.pid {
            kill_tree(pid);
        }
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

/// The pid of the one running process whose `/proc/{pid}/cmdline` contains `marker`.
fn pid_by_marker(marker: &str) -> Option<u32> {
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let ppid = stat
            .rsplit(')')
            .next()
            .and_then(|rest| rest.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u32>().ok());
        if ppid != Some(std::process::id()) {
            continue;
        }
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        if String::from_utf8_lossy(&cmdline).contains(marker) {
            return Some(pid);
        }
    }
    None
}

/// `pid` and every process descended from it, by walking `/proc/{pid}/stat`'s ppid field —
/// chrome's zygote forks its renderer and utility processes without putting them in their own
/// process group, so they must be found and killed individually.
fn descendants(pid: u32) -> Vec<u32> {
    let mut all = vec![pid];
    let mut i = 0;
    while i < all.len() {
        let parent = all[i];
        i += 1;
        let Ok(entries) = std::fs::read_dir("/proc") else {
            break;
        };
        for entry in entries.flatten() {
            let Ok(child) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            if all.contains(&child) {
                continue;
            }
            let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            let ppid = stat
                .rsplit(')')
                .next()
                .and_then(|rest| rest.split_whitespace().nth(1))
                .and_then(|s| s.parse::<u32>().ok());
            if ppid == Some(parent) {
                all.push(child);
            }
        }
    }
    all
}

fn kill_tree(pid: u32) {
    for p in descendants(pid) {
        let _ = std::process::Command::new("kill")
            .args(["-9", &p.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// A long-lived headless browser; pages are opened once and reused across renders.
///
/// Renders that run at once go to separate browser processes, up to one per two CPUs: a
/// browser encodes every screenshot on its one UI thread, so pages sharing a process queue
/// behind each other's PNGs.
pub struct Browser {
    chrome: PathBuf,
    processes: Mutex<Vec<Arc<Process>>>,
    launching: tokio::sync::Mutex<()>,
    pages: Mutex<Vec<Pooled>>,
}

impl Browser {
    pub async fn launch(chrome: impl AsRef<Path>) -> Result<Self, BrowserError> {
        let chrome = chrome.as_ref();
        let process = Process::launch(chrome).await?;
        Ok(Self {
            chrome: chrome.to_owned(),
            processes: Mutex::new(vec![Arc::new(process)]),
            launching: tokio::sync::Mutex::default(),
            pages: Mutex::default(),
        })
    }

    /// False once the connection to a browser process is gone, as when it died.
    pub fn is_alive(&self) -> bool {
        self.processes
            .lock()
            .unwrap()
            .iter()
            .all(|p| !p.events.is_finished())
    }

    /// A full-page PNG of one matrix cell.
    pub async fn render(&self, spec: &Spec, cell: &Cell) -> Result<Shot, BrowserError> {
        let html = crate::html(spec, cell)?;
        let breakpoint = &spec.breakpoints[&cell.breakpoint];
        self.render_html(&html, breakpoint.width, breakpoint.height)
            .await
    }

    /// What [`render`](Self::render) and [`export`](Self::export) give for one matrix cell, from
    /// a single page load, with how long each step took. The page is walked for its tree while
    /// the browser rasterises and encodes the screenshot, so those two steps overlap. When `crop`
    /// names a node id, the snapshot also carries a PNG of just that node, cut from the same shot.
    pub async fn snapshot(
        &self,
        spec: &Spec,
        cell: &Cell,
        crop: Option<&str>,
    ) -> Result<Snapshot, BrowserError> {
        let html = crate::html(spec, cell)?;
        let breakpoint = &spec.breakpoints[&cell.breakpoint];
        let (width, height) = (breakpoint.width, breakpoint.height);
        let pooled = self.checkout().await?;
        let page = &pooled.page;
        let result = async {
            let started = Instant::now();
            let content_height = open(page, &rendered(&html), width, height)
                .await?
                .max(height.into());
            let open_ms = ms(started);
            let started = Instant::now();
            grow(page, width, height, content_height).await?;
            let shot = async {
                let png = screenshot(page, width, content_height).await?;
                Ok::<_, BrowserError>((png, ms(started)))
            };
            let walk = async {
                page.evaluate("new Promise(r => requestAnimationFrame(() => setTimeout(r)))")
                    .await?;
                let started = Instant::now();
                let tree = tree(page, cell).await?;
                Ok::<_, BrowserError>((tree, ms(started)))
            };
            let ((png, screenshot_ms), (tree, export_ms)) = futures::try_join!(shot, walk)?;
            let times = StepTimes {
                open_ms,
                screenshot_ms,
                export_ms,
            };
            let crop = match crop {
                Some(id) => {
                    let bounds = tree
                        .find(id)
                        .ok_or_else(|| BrowserError::NoNode(id.to_owned()))?
                        .bounds;
                    Some(export::crop(&png, bounds).map_err(CdpError::msg)?)
                }
                None => None,
            };
            Ok::<_, BrowserError>((png, tree, times, crop))
        }
        .await;
        let requests = std::mem::take(&mut *pooled.requests.lock().unwrap());
        self.checkin(pooled, result.as_ref().err()).await;
        let (png, tree, times, crop) = result?;
        Ok(Snapshot {
            shot: Shot { png, requests },
            tree,
            times,
            crop,
        })
    }

    /// A full-page PNG of `html` in a `width`×`height` viewport, with the requests its page made.
    pub async fn render_html(
        &self,
        html: &str,
        width: u32,
        height: u32,
    ) -> Result<Shot, BrowserError> {
        let (png, requests) = self
            .with_page(html, width, height, |page, content_height| async move {
                grow(&page, width, height, content_height).await?;
                screenshot(&page, width, content_height).await
            })
            .await;
        Ok(Shot {
            png: png?,
            requests,
        })
    }

    /// The semantic tree of one matrix cell and, when `crop` names a node id, a PNG of that node.
    pub async fn export(
        &self,
        spec: &Spec,
        cell: &Cell,
        crop: Option<&str>,
    ) -> Result<Export, BrowserError> {
        let html = crate::html(spec, cell)?;
        let breakpoint = &spec.breakpoints[&cell.breakpoint];
        let (width, height) = (breakpoint.width, breakpoint.height);
        let (result, _) = self
            .with_page(&html, width, height, |page, content_height| async move {
                let tree = tree(&page, cell).await?;
                let Some(id) = crop else {
                    return Ok(Export { tree, crop: None });
                };
                let bounds = tree
                    .find(id)
                    .ok_or_else(|| BrowserError::NoNode(id.to_owned()))?
                    .bounds;
                grow(&page, width, height, content_height).await?;
                let png = screenshot(&page, width, content_height).await?;
                let crop = export::crop(&png, bounds).map_err(CdpError::msg)?;
                Ok(Export {
                    tree,
                    crop: Some(crop),
                })
            })
            .await;
        result
    }

    /// Runs `f` on a pooled page showing `html`, once its fonts are ready, with the requests it made.
    async fn with_page<T, F, Fut>(
        &self,
        html: &str,
        width: u32,
        height: u32,
        f: F,
    ) -> (Result<T, BrowserError>, Vec<Request>)
    where
        F: FnOnce(Page, f64) -> Fut,
        Fut: Future<Output = Result<T, BrowserError>>,
    {
        let pooled = match self.checkout().await {
            Ok(pooled) => pooled,
            Err(e) => return (Err(e), Vec::new()),
        };
        let document = rendered(html);
        let result = match open(&pooled.page, &document, width, height).await {
            Ok(content_height) => f(pooled.page.clone(), content_height.max(height.into())).await,
            Err(e) => Err(e),
        };
        let requests = std::mem::take(&mut *pooled.requests.lock().unwrap());
        self.checkin(pooled, result.as_ref().err()).await;
        (result, requests)
    }

    /// The process to open another page in: one without pages if any, else a newly launched
    /// one while there are fewer than one per two CPUs, else the one with the fewest pages.
    async fn process(&self) -> Result<Arc<Process>, BrowserError> {
        let _launching = self.launching.lock().await;
        let least = self
            .processes
            .lock()
            .unwrap()
            .iter()
            .min_by_key(|p| p.pages.load(Ordering::Relaxed))
            .cloned();
        let process = match least {
            Some(p) if p.pages.load(Ordering::Relaxed) == 0 || !self.room_for_another() => p,
            _ => {
                let p = Arc::new(Process::launch(&self.chrome).await?);
                self.processes.lock().unwrap().push(p.clone());
                p
            }
        };
        process.pages.fetch_add(1, Ordering::Relaxed);
        Ok(process)
    }

    fn room_for_another(&self) -> bool {
        let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
        self.processes.lock().unwrap().len() < (cpus / 2).max(1)
    }

    /// Takes a page from the pool, opening and configuring a fresh one if none is free.
    async fn checkout(&self) -> Result<Pooled, BrowserError> {
        if let Some(pooled) = self.pages.lock().unwrap().pop() {
            return Ok(pooled);
        }
        let process = self.process().await?;
        let page = match process.browser.new_page("about:blank").await {
            Ok(page) => page,
            Err(e) => {
                process.pages.fetch_sub(1, Ordering::Relaxed);
                return Err(e.into());
            }
        };
        let configured = async {
            page.execute(
                fetch::EnableParams::builder()
                    .pattern(fetch::RequestPattern::builder().url_pattern("*").build())
                    .build(),
            )
            .await?;
            page.execute(SetCacheDisabledParams::new(true)).await?;
            page.execute(
                SetEmulatedMediaParams::builder()
                    .features(vec![
                        MediaFeature::new("prefers-reduced-motion", "reduce"),
                        MediaFeature::new("prefers-color-scheme", "light"),
                    ])
                    .build(),
            )
            .await?;
            page.event_listener::<EventRequestPaused>().await
        }
        .await;
        let paused = match configured {
            Ok(paused) => paused,
            Err(e) => {
                let _ = page.close().await;
                process.pages.fetch_sub(1, Ordering::Relaxed);
                return Err(e.into());
            }
        };
        let requests = Arc::new(Mutex::new(Vec::new()));
        let listener = tokio::spawn(block(page.clone(), paused, requests.clone()));
        Ok(Pooled {
            page,
            process,
            requests,
            listener,
        })
    }

    /// Returns a page to the pool for the next render, closes it after a browser error, or
    /// closes it anyway once its process already has `MAX_IDLE_PAGES` idle, so a server taking
    /// many concurrent requests does not accumulate tabs (and each one's Fetch listener) forever.
    async fn checkin(&self, pooled: Pooled, error: Option<&BrowserError>) {
        let over_limit = || {
            self.pages
                .lock()
                .unwrap()
                .iter()
                .filter(|p| Arc::ptr_eq(&p.process, &pooled.process))
                .count()
                >= MAX_IDLE_PAGES
        };
        match error {
            Some(BrowserError::Cdp(_)) => {
                let _ = pooled.page.clone().close().await;
                pooled.process.pages.fetch_sub(1, Ordering::Relaxed);
            }
            _ if over_limit() => {
                let _ = pooled.page.clone().close().await;
                pooled.process.pages.fetch_sub(1, Ordering::Relaxed);
            }
            _ => self.pages.lock().unwrap().push(pooled),
        }
    }

    pub async fn close(self) {
        drop(self.pages.into_inner().unwrap());
        for process in self.processes.into_inner().unwrap() {
            if let Ok(process) = Arc::try_unwrap(process) {
                process.close().await;
            }
        }
    }
}

/// Writes `document` into `page` directly (no network round trip) and returns its content
/// height once the fonts are ready, at the given viewport size.
async fn open(page: &Page, document: &str, width: u32, height: u32) -> Result<f64, BrowserError> {
    resize(page, width, height.into()).await?;
    page.set_content(document).await?;
    Ok(page
        .evaluate(
            "document.fonts.ready.then(() => new Promise(r => requestAnimationFrame(() => \
             r(document.documentElement.scrollHeight))))",
        )
        .await?
        .into_value()
        .map_err(|e| CdpError::msg(e.to_string()))?)
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1e3
}

/// The semantic tree of the document open in `page`, showing `cell`.
async fn tree(page: &Page, cell: &Cell) -> Result<Tree, BrowserError> {
    let nodes: Vec<TreeNode> = page
        .evaluate(export::SCRIPT)
        .await?
        .into_value()
        .map_err(|e| CdpError::msg(e.to_string()))?;
    Ok(Tree::new(cell.clone(), nodes))
}

async fn resize(page: &Page, width: u32, height: f64) -> Result<(), BrowserError> {
    page.execute(SetDeviceMetricsOverrideParams::new(
        i64::from(width),
        height as i64,
        1.0,
        false,
    ))
    .await?;
    Ok(())
}

/// Makes the viewport as tall as the `content_height` document when it is taller than `height`,
/// so the screenshot that follows finds it all in view rather than having the browser resize
/// the page to capture it and back. Nothing in a spec's layout depends on the viewport height,
/// so the page lays out as it did.
async fn grow(
    page: &Page,
    width: u32,
    height: u32,
    content_height: f64,
) -> Result<(), BrowserError> {
    if content_height > height.into() {
        resize(page, width, content_height).await?;
    }
    Ok(())
}

/// A PNG of the page's top `height` pixels, all in view, encoded for speed: the pixels are the
/// same as at the default compression and still byte-identical between renders, at less than
/// half the cost.
async fn screenshot(page: &Page, width: u32, height: f64) -> Result<Vec<u8>, BrowserError> {
    let png = page
        .execute(
            CaptureScreenshotParams::builder()
                .optimize_for_speed(true)
                .clip(Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: width.into(),
                    height,
                    scale: 1.0,
                })
                .build(),
        )
        .await?;
    Ok(STANDARD
        .decode(&png.result.data)
        .map_err(|e| CdpError::msg(e.to_string()))?)
}

/// Blocks every request the page itself makes: the document and the vendored fonts are written
/// in directly, so anything reaching the network here is a remote resource the render must not
/// wait on or depend on.
async fn block(
    page: Page,
    mut paused: EventStream<EventRequestPaused>,
    requests: Arc<Mutex<Vec<Request>>>,
) {
    while let Some(event) = paused.next().await {
        requests.lock().unwrap().push(Request {
            url: event.request.url.clone(),
        });
        // A request the page dropped meanwhile cannot be answered; the rest still can.
        let _ = page
            .execute(FailRequestParams::new(
                event.request_id.clone(),
                ErrorReason::BlockedByClient,
            ))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn launch() -> Browser {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let chrome = std::process::Command::new(root.join("../../tools/chromium.sh"))
            .output()
            .unwrap();
        Browser::launch(String::from_utf8(chrome.stdout).unwrap().trim())
            .await
            .unwrap()
    }

    fn example(name: &str) -> Spec {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        renderwright_spec::load(&root.join("../../examples").join(name)).unwrap()
    }

    fn home(breakpoint: &str) -> Cell {
        Cell {
            target: crate::Target::Screen("home".to_owned()),
            breakpoint: breakpoint.to_owned(),
            theme: "dark".to_owned(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cells_rendered_at_once_get_a_browser_process_each() {
        let browser = launch().await;
        let spec = example("spacex");
        let cells = [home("desktop"), home("mobile")];
        let snapshots =
            futures::future::join_all(cells.iter().map(|cell| browser.snapshot(&spec, cell, None)))
                .await;
        let processes = browser.processes.lock().unwrap().len();
        browser.close().await;
        assert!(snapshots.iter().all(Result::is_ok));
        // Below 4 cpus, `room_for_another` caps at one process regardless of this feature, so
        // the count can't tell a working implementation from a broken one; only assert where it can.
        let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
        if cpus >= 4 {
            assert_eq!(processes, 2, "each breakpoint gets its own browser process");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_tall_page_renders_as_the_browser_captures_it_beyond_the_viewport() {
        let browser = launch().await;
        let spec = example("spacex");
        for breakpoint in ["desktop", "mobile"] {
            let cell = home(breakpoint);
            let shot = browser.render(&spec, &cell).await.unwrap();
            let size = &spec.breakpoints[breakpoint];
            let pooled = browser.checkout().await.unwrap();
            let html = rendered(&crate::html(&spec, &cell).unwrap());
            let height = open(&pooled.page, &html, size.width, size.height)
                .await
                .unwrap();
            let beyond = pooled
                .page
                .execute(
                    CaptureScreenshotParams::builder()
                        .capture_beyond_viewport(true)
                        .optimize_for_speed(true)
                        .clip(Viewport {
                            x: 0.0,
                            y: 0.0,
                            width: size.width.into(),
                            height,
                            scale: 1.0,
                        })
                        .build(),
                )
                .await
                .unwrap();
            browser.checkin(pooled, None).await;
            assert!(
                height > size.height.into(),
                "{cell}: the page is taller than its viewport"
            );
            assert!(
                shot.png == STANDARD.decode(&beyond.result.data).unwrap(),
                "{cell}: the render is the browser's own capture beyond the viewport"
            );
        }
        browser.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn failed_exports_leave_no_tabs_open() {
        use chromiumoxide::cdp::browser_protocol::target::GetTargetsParams;
        let browser = launch().await;
        let spec = example("minimal");
        let cell = home("desktop");
        let pages = || async {
            let processes = browser.processes.lock().unwrap().clone();
            let mut pages = 0;
            for process in processes {
                let targets = process
                    .browser
                    .execute(GetTargetsParams::default())
                    .await
                    .unwrap();
                pages += targets
                    .result
                    .target_infos
                    .iter()
                    .filter(|t| t.r#type == "page")
                    .count();
            }
            pages
        };
        browser.export(&spec, &cell, None).await.unwrap();
        let before = pages().await;
        for _ in 0..3 {
            let error = browser.export(&spec, &cell, Some("no-such-id")).await;
            assert!(matches!(error, Err(BrowserError::NoNode(_))));
        }
        let after = pages().await;
        browser.close().await;
        assert_eq!(after, before, "a failed export closes or reuses its page");
    }

    #[test]
    fn only_a_failed_connection_counts_as_a_lost_browser() {
        assert!(BrowserError::Cdp(CdpError::NoResponse).lost_browser());
        assert!(!BrowserError::Cdp(CdpError::msg("crop outside the page")).lost_browser());
        assert!(!BrowserError::NoNode("cta".into()).lost_browser());
    }
}

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chromiumoxide::cdp::browser_protocol::emulation::{
    MediaFeature, SetDeviceMetricsOverrideParams, SetEmulatedMediaParams,
};
use chromiumoxide::cdp::browser_protocol::fetch::{
    self, EventRequestPaused, FailRequestParams, FulfillRequestParams, HeaderEntry,
};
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

/// Where the rendered document lives; nothing under it touches the network.
pub const ORIGIN: &str = "http://renderwright.invalid";

/// Where the vendored fonts are served, by the page and by the API alike.
pub const FONTS_PATH: &str = "/v1/fonts/";

/// The vendored fonts, served under FONTS_PATH.
pub const FONTS: &[(&str, &[u8])] = &[
    ("Inter.woff2", include_bytes!("../fonts/Inter.woff2")),
    (
        "JetBrainsMono.woff2",
        include_bytes!("../fonts/JetBrainsMono.woff2"),
    ),
];

const PAGE_CSS: &str = "\
@font-face{font-family:\"Inter\";font-style:normal;font-weight:100 900;font-display:block;src:url(/v1/fonts/Inter.woff2) format(\"woff2\")}
@font-face{font-family:\"JetBrains Mono\";font-style:normal;font-weight:100 800;font-display:block;src:url(/v1/fonts/JetBrainsMono.woff2) format(\"woff2\")}
html{font-family:\"Inter\",sans-serif;scrollbar-width:none}
::-webkit-scrollbar{display:none}
*,::before,::after{animation:none!important;transition:none!important;caret-color:transparent!important;scroll-behavior:auto!important}
";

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

/// One request the page made, and whether it was served locally or blocked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub served: bool,
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub png: Vec<u8>,
    pub requests: Vec<Request>,
}

/// Timings for one profiled render, in milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct StepTimes {
    /// Opening the page, navigating to the document and waiting for `document.fonts.ready`.
    pub open_ms: f64,
    pub screenshot_ms: f64,
}

/// The HTML document the browser renders: `html` with the vendored fonts and the frozen motion.
pub fn document(html: &str) -> String {
    let style = format!("<style>\n{PAGE_CSS}</style>\n");
    match html.find("</head>") {
        Some(at) => format!("{}{style}{}", &html[..at], &html[at..]),
        None => style + html,
    }
}

struct Served {
    document: String,
    requests: Mutex<Vec<Request>>,
}

/// A long-lived headless browser; each render gets a page of its own.
pub struct Browser {
    browser: chromiumoxide::Browser,
    events: JoinHandle<()>,
    profile: PathBuf,
}

impl Browser {
    pub async fn launch(chrome: impl AsRef<Path>) -> Result<Self, BrowserError> {
        static LAUNCHES: AtomicUsize = AtomicUsize::new(0);
        let chrome = chrome.as_ref();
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
        Ok(Self {
            browser,
            events,
            profile,
        })
    }

    /// False once the connection to the browser is gone, as when its process died.
    pub fn is_alive(&self) -> bool {
        !self.events.is_finished()
    }

    /// A full-page PNG of one matrix cell.
    pub async fn render(&self, spec: &Spec, cell: &Cell) -> Result<Shot, BrowserError> {
        let html = crate::html(spec, cell)?;
        let breakpoint = &spec.breakpoints[&cell.breakpoint];
        self.render_html(&html, breakpoint.width, breakpoint.height)
            .await
    }

    /// Like [`render`](Self::render), but times opening/navigating the page and the
    /// screenshot separately, for the benchmark harness.
    pub async fn render_profiled(
        &self,
        spec: &Spec,
        cell: &Cell,
    ) -> Result<(Shot, StepTimes), BrowserError> {
        let html = crate::html(spec, cell)?;
        let breakpoint = &spec.breakpoints[&cell.breakpoint];
        let (width, height) = (breakpoint.width, breakpoint.height);
        let page = self.browser.new_page("about:blank").await?;
        let served = Arc::new(Served {
            document: document(&html),
            requests: Mutex::default(),
        });
        let result = async {
            let paused = page.event_listener::<EventRequestPaused>().await?;
            let fetch = tokio::spawn(serve(page.clone(), paused, served.clone()));
            let opened = Instant::now();
            let content_height = open(&page, width, height).await;
            let open_ms = opened.elapsed().as_secs_f64() * 1e3;
            let content_height = content_height?;
            let shot_started = Instant::now();
            let png = screenshot(&page, width, content_height.max(height.into())).await;
            let screenshot_ms = shot_started.elapsed().as_secs_f64() * 1e3;
            fetch.abort();
            Ok::<_, BrowserError>((png?, StepTimes { open_ms, screenshot_ms }))
        }
        .await;
        let _ = page.close().await;
        let requests = std::mem::take(&mut *served.requests.lock().unwrap());
        let (png, times) = result?;
        Ok((Shot { png, requests }, times))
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
        let width = breakpoint.width;
        let (result, _) = self
            .with_page(
                &html,
                width,
                breakpoint.height,
                |page, content_height| async move {
                    let nodes: Vec<TreeNode> = page
                        .evaluate(export::SCRIPT)
                        .await?
                        .into_value()
                        .map_err(|e| CdpError::msg(e.to_string()))?;
                    let tree = Tree::new(cell.clone(), nodes);
                    let Some(id) = crop else {
                        return Ok(Export { tree, crop: None });
                    };
                    let bounds = tree
                        .find(id)
                        .ok_or_else(|| BrowserError::NoNode(id.to_owned()))?
                        .bounds;
                    let png = screenshot(&page, width, content_height).await?;
                    let crop = export::crop(&png, bounds).map_err(CdpError::msg)?;
                    Ok(Export {
                        tree,
                        crop: Some(crop),
                    })
                },
            )
            .await;
        result
    }

    /// Runs `f` on a fresh page showing `html`, once its fonts are ready, with the requests it made.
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
        let page = match self.browser.new_page("about:blank").await {
            Ok(page) => page,
            Err(e) => return (Err(e.into()), Vec::new()),
        };
        let served = Arc::new(Served {
            document: document(html),
            requests: Mutex::default(),
        });
        let result = match page.event_listener::<EventRequestPaused>().await {
            Ok(paused) => {
                let fetch = tokio::spawn(serve(page.clone(), paused, served.clone()));
                let result = match open(&page, width, height).await {
                    Ok(content_height) => f(page.clone(), content_height.max(height.into())).await,
                    Err(e) => Err(e),
                };
                fetch.abort();
                result
            }
            Err(e) => Err(e.into()),
        };
        let _ = page.close().await;
        let requests = std::mem::take(&mut *served.requests.lock().unwrap());
        (result, requests)
    }

    pub async fn close(mut self) {
        let _ = self.browser.close().await;
        let _ = self.browser.wait().await;
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.events.abort();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

/// Loads the document into `page` and returns its content height once the fonts are ready.
async fn open(page: &Page, width: u32, height: u32) -> Result<f64, BrowserError> {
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
    page.execute(SetDeviceMetricsOverrideParams::new(
        i64::from(width),
        i64::from(height),
        1.0,
        false,
    ))
    .await?;
    page.goto(format!("{ORIGIN}/")).await?;
    Ok(page
        .evaluate(
            "document.fonts.ready.then(() => new Promise(r => requestAnimationFrame(() => \
             r(document.documentElement.scrollHeight))))",
        )
        .await?
        .into_value()
        .map_err(|e| CdpError::msg(e.to_string()))?)
}

async fn screenshot(page: &Page, width: u32, height: f64) -> Result<Vec<u8>, BrowserError> {
    let png = page
        .execute(
            CaptureScreenshotParams::builder()
                .capture_beyond_viewport(true)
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

/// Answers every paused request of one page: its document and the fonts, or a block.
async fn serve(page: Page, mut paused: EventStream<EventRequestPaused>, served: Arc<Served>) {
    while let Some(event) = paused.next().await {
        let url = &event.request.url;
        let body = match url.strip_prefix(ORIGIN) {
            Some("/") => Some(("text/html; charset=utf-8", served.document.as_bytes())),
            Some(path) => path.strip_prefix(FONTS_PATH).and_then(|name| {
                FONTS
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, bytes)| ("font/woff2", *bytes))
            }),
            None => None,
        };
        served.requests.lock().unwrap().push(Request {
            url: url.clone(),
            served: body.is_some(),
        });
        let id = event.request_id.clone();
        // A request the page dropped meanwhile cannot be answered; the rest still can.
        let _ = match body {
            Some((mime, bytes)) => page
                .execute(
                    FulfillRequestParams::builder()
                        .request_id(id)
                        .response_code(200)
                        .response_header(HeaderEntry::new("Content-Type", mime))
                        .body(chromiumoxide::Binary::from(STANDARD.encode(bytes)))
                        .build()
                        .unwrap(),
                )
                .await
                .map(drop),
            None => page
                .execute(FailRequestParams::new(id, ErrorReason::BlockedByClient))
                .await
                .map(drop),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_failed_connection_counts_as_a_lost_browser() {
        assert!(BrowserError::Cdp(CdpError::NoResponse).lost_browser());
        assert!(!BrowserError::Cdp(CdpError::msg("crop outside the page")).lost_browser());
        assert!(!BrowserError::NoNode("cta".into()).lost_browser());
    }
}

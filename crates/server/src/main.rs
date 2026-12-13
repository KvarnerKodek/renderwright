use std::path::PathBuf;

use renderwright_server::{Config, app};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let env = |name| std::env::var_os(name).map(PathBuf::from);
    let config = Config {
        root: env("RENDERWRIGHT_ROOT").unwrap_or_else(|| PathBuf::from(".")),
        chrome: env("RENDERWRIGHT_CHROME"),
        viewer: env("RENDERWRIGHT_VIEWER"),
        allow_save: std::env::var_os("RENDERWRIGHT_ALLOW_SAVE").is_some(),
    };
    let addr = std::env::var("RENDERWRIGHT_ADDR").unwrap_or_else(|_| "127.0.0.1:8097".to_owned());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app(config)?)
        .with_graceful_shutdown(terminated())
        .await
}

/// SIGTERM or SIGINT (SIGKILL cannot be caught): lets `main` return and the app's state —
/// its browser pool included — drop, so chromiumoxide's `kill_on_drop` kills Chrome too.
async fn terminated() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install a SIGTERM handler");
        tokio::select! {
            _ = term.recv() => {},
            _ = tokio::signal::ctrl_c() => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

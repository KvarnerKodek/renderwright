use std::path::PathBuf;

use renderwright_server::{Config, app};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let env = |name| std::env::var_os(name).map(PathBuf::from);
    let config = Config {
        root: env("RENDERWRIGHT_ROOT").unwrap_or_else(|| PathBuf::from(".")),
        chrome: env("RENDERWRIGHT_CHROME"),
        viewer: env("RENDERWRIGHT_VIEWER"),
    };
    let addr = std::env::var("RENDERWRIGHT_ADDR").unwrap_or_else(|_| "0.0.0.0:8097".to_owned());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app(config)?).await
}

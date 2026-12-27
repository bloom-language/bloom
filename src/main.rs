mod catalog;
mod example;
mod guest;

use anyhow::{Context, Result, bail};
use axum::{Json, Router, response::Html, routing::get};
use std::{path::PathBuf, sync::Arc};

const HELP: &str = "Usage: bloom serve [--port PORT] [COMPONENT.wasm ...]
Browse prebuilt flora. Defaults to core, Rust and Mermaid in target/wasm32-wasip2/debug.
Build them with cargo build --target wasm32-wasip2 -p bloom-core -p bloom-rust -p bloom-mermaid";

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("serve") => (),
        Some("--help" | "-h") | None => {
            println!("{HELP}");
            return Ok(());
        }
        _ => bail!("{HELP}"),
    }
    let mut port = 3000u16;
    let mut paths = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().context("missing port")?.parse()?,
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            _ if arg.starts_with('-') => bail!("Unknown option {arg}\n{HELP}"),
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    if paths.is_empty() {
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| "target".into());
        paths.extend(
            ["core", "rust", "mermaid"]
                .map(|name| target.join(format!("wasm32-wasip2/debug/bloom_{name}.wasm"))),
        );
    }
    let (catalog, runtime) = guest::discover(paths)?;
    let catalog = Arc::new(catalog);
    let examples = catalog.clone();
    let app = Router::new()
        .route(
            "/api/parse",
            axum::routing::post(move |request| example::parse(examples, runtime, request)),
        )
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/example.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../web/example.js"),
                )
            }),
        )
        .route(
            "/meta.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../web/meta.js"),
                )
            }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [("content-type", "text/css")],
                    include_str!("../web/style.css"),
                )
            }),
        )
        .route("/api/vocabulary", get(move || async move { Json(catalog) }));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    println!("Bloom Meta • http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

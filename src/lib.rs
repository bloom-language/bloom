use bloom_cli_sdk::Catalog;
mod example;
mod guest;
mod inspection;
mod paragraphs;
mod project;

use anyhow::{Context, Result, bail};
use axum::{Json, Router, response::Html, routing::get};
use std::{
    ffi::OsString,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
};

const HELP: &str = "Usage: bloom serve [--demo] [--port PORT] [COMPONENT.wasm ...]
       bloom build
       bloom inspect
       bloom parse KIND FILE [--demo] [COMPONENT.wasm ...]
Inspect declarations and source outlines under the nearest Bloom.toml as JSON.
Parse a single example as in Meta and print JSON. Invalid examples exit unsuccessfully.
Build, inspect, serve and parse use Bloom.toml in trusted projects.
Without a manifest, serve and parse use prebuilt core, Rust and Mermaid in target/wasm32-wasip2/debug.
Use --demo to add bloom-demo for ambiguity and lazy expansion examples.
Build them with cargo build --target wasm32-wasip2 -p bloom-core -p bloom-rust -p bloom-mermaid -p bloom-demo";

/// Run the CLI with process I/O. The first argument is the program name.
pub fn main(args: impl IntoIterator<Item = OsString>) -> Result<ExitCode> {
    Invocation {
        cwd: std::env::current_dir()?,
        args: args.into_iter().skip(1).collect(),
    }
    .run(&mut io::stdout(), &mut io::stderr())
}

/// Arguments exclude the program name. Relative paths resolve against cwd.
pub struct Invocation {
    pub cwd: PathBuf,
    pub args: Vec<OsString>,
}

impl Invocation {
    /// Command failures are exit codes. Failure to report an error propagates.
    pub fn run(self, stdout: &mut dyn Write, stderr: &mut dyn Write) -> Result<ExitCode> {
        match self.execute(stdout) {
            Ok(code) => Ok(code),
            Err(error) => {
                writeln!(stderr, "Error: {error:#}")?;
                Ok(ExitCode::FAILURE)
            }
        }
    }

    fn execute(self, stdout: &mut dyn Write) -> Result<ExitCode> {
        let cwd = self.cwd;
        let mut args = self.args.into_iter();
        let command = args.next().unwrap_or_else(|| "--help".into());
        let parse = match command.to_str() {
            Some("inspect" | "build") => {
                match args.next().as_deref().map(|s| s.to_str()) {
                    None => (),
                    Some(Some("-h" | "--help")) => {
                        writeln!(stdout, "{HELP}")?;
                        return Ok(ExitCode::SUCCESS);
                    }
                    _ => bail!("{HELP}"),
                }
                let root = project::find(&cwd).context("No enclosing Bloom.toml")?;
                let project = project::Project::open(root)?;
                if command == "build" {
                    return Ok(ExitCode::SUCCESS);
                }
                let output = project.inspect()?.output;
                serde_json::to_writer_pretty(&mut *stdout, &output)?;
                writeln!(stdout)?;
                return Ok(if output.valid() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                });
            }
            Some("serve") => false,
            Some("parse") => true,
            Some("--help" | "-h") => {
                writeln!(stdout, "{HELP}")?;
                return Ok(ExitCode::SUCCESS);
            }
            _ => bail!("{HELP}"),
        };
        let mut port = 3000u16;
        let mut demo = false;
        let mut paths = Vec::new();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--demo") => demo = true,
                Some("--port") if !parse => {
                    port = args
                        .next()
                        .context("missing port")?
                        .to_str()
                        .context("invalid port")?
                        .parse()?
                }
                Some("--help" | "-h") => {
                    writeln!(stdout, "{HELP}")?;
                    return Ok(ExitCode::SUCCESS);
                }
                Some(flag) if flag.starts_with('-') => bail!("Unknown option {flag}\n{HELP}"),
                _ => paths.push(PathBuf::from(arg)),
            }
        }
        let request = if parse {
            anyhow::ensure!(paths.len() >= 2, "Expected KIND FILE\n{HELP}");
            let kind = paths
                .remove(0)
                .into_os_string()
                .into_string()
                .map_err(|_| anyhow::anyhow!("invalid kind"))?;
            let file = paths.remove(0);
            let source = std::fs::read_to_string(cwd.join(&file))
                .with_context(|| format!("Cannot read {}", file.display()))?;
            Some(example::Request { kind, source })
        } else {
            None
        };
        if demo && !paths.is_empty() {
            bail!("Use --demo with the default components or list all paths explicitly");
        }
        if paths.is_empty()
            && !demo
            && let Some(root) = project::find(&cwd)
        {
            let project = project::Project::open(root)?;
            if let Some(request) = request {
                let index = project.sources(false)?.workspace;
                return print_parse(project.catalog, project.runtime, request, &index, stdout);
            }
            let snapshot = project.inspect()?;
            tokio::runtime::Runtime::new()?.block_on(serve(
                project.catalog,
                project.runtime,
                Some(snapshot),
                port,
                stdout,
            ))?;
            return Ok(ExitCode::SUCCESS);
        }
        if paths.is_empty() {
            let target = std::env::var_os("CARGO_TARGET_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| "target".into());
            if demo {
                paths.push(target.join("wasm32-wasip2/debug/bloom_demo.wasm"));
            }
            paths.extend(
                ["core", "rust", "mermaid"]
                    .map(|name| target.join(format!("wasm32-wasip2/debug/bloom_{name}.wasm"))),
            );
        }
        let (catalog, runtime) = guest::discover(paths.into_iter().map(|p| cwd.join(p)).collect())?;
        let catalog = Arc::new(catalog);
        if let Some(request) = request {
            return print_parse(catalog, runtime, request, &Default::default(), stdout);
        }
        tokio::runtime::Runtime::new()?.block_on(serve(catalog, runtime, None, port, stdout))?;
        Ok(ExitCode::SUCCESS)
    }
}

fn print_parse(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    request: example::Request,
    outlines: &Arc<guest::outlines::Workspace>,
    stdout: &mut dyn Write,
) -> Result<ExitCode> {
    let result = example::inspect(catalog, runtime, request, outlines)
        .map_err(|(_, msg)| anyhow::Error::msg(msg))?;
    serde_json::to_writer_pretty(&mut *stdout, &result)?;
    writeln!(stdout)?;
    Ok(if result.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

async fn serve(
    catalog: Arc<Catalog>,

    runtime: Arc<guest::Runtime>,
    snapshot: Option<inspection::Snapshot>,
    port: u16,
    stdout: &mut dyn Write,
) -> Result<()> {
    let outlines = snapshot
        .as_ref()
        .map(|s| s.workspace.clone())
        .unwrap_or_default();
    let snapshot = Arc::new(snapshot.map(|s| s.output));
    let examples = catalog.clone();
    let app = Router::new()
        .route(
            "/api/parse",
            axum::routing::post(move |request| {
                example::parse(examples, runtime, outlines, request)
            }),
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
        .route("/api/workspace", get(move || async move { Json(snapshot) }))
        .route("/api/vocabulary", get(move || async move { Json(catalog) }));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    writeln!(stdout, "Bloom Meta • http://{}", listener.local_addr()?)?;
    stdout.flush()?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/support/components.rs"]
mod components;

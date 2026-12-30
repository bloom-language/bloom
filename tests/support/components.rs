use anyhow::{Context, Result, ensure};
use std::{path::PathBuf, process::Command};

/// Ask Cargo for the actual artifact paths, including custom target directories.
/// Cargo serializes concurrent builds and reuses up-to-date components.
pub fn build(names: &[&str]) -> Result<Vec<PathBuf>> {
    if names.is_empty() {
        return Ok(vec![]);
    }
    let mut cargo = Command::new(env!("CARGO"));
    cargo.current_dir(env!("CARGO_MANIFEST_DIR")).args([
        "build",
        "--locked",
        "--target",
        "wasm32-wasip2",
        "--message-format=json-render-diagnostics",
    ]);
    for name in names {
        cargo.arg("-p").arg(format!("bloom-{name}"));
    }
    let output = cargo.output().context("building fixture flora")?;
    ensure!(
        output.status.success(),
        "Could not build fixture flora: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut paths = Vec::new();
    for line in output
        .stdout
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
    {
        #[derive(serde::Deserialize)]
        struct Message {
            #[serde(default)]
            filenames: Vec<PathBuf>,
        }
        let message: Message = serde_json::from_slice(line)?;
        paths.extend(
            message
                .filenames
                .into_iter()
                .filter(|p| p.extension().is_some_and(|ext| ext == "wasm")),
        );
    }
    names
        .iter()
        .map(|name| {
            let file = format!("bloom_{name}.wasm");
            paths
                .iter()
                .find(|p| p.ends_with(&file))
                .cloned()
                .with_context(|| format!("Cargo did not produce {file}"))
        })
        .collect()
}

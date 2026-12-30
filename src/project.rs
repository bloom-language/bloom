//! Manifest resolution and component preparation for a single Bloom project.
use crate::guest;
use anyhow::{Context, Result, bail, ensure};
use bloom_cli_sdk::Catalog;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Manifest {
    #[serde(rename = "start-page")]
    start_page: Option<String>,
    discovery: Discovery,
    flora: BTreeMap<String, Dependency>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Discovery {
    src: Option<PathBuf>,
    extensions: Extensions,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Extensions {
    bloom: Option<bool>,
    md: Option<bool>,
    rs: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Dependency {
    Version(String),
    Registry { package: String, version: String },
    Local { path: PathBuf },
}

pub struct Project {
    pub start_page: Option<String>,
    pub root: PathBuf,
    pub src: PathBuf,
    pub bloom: bool,
    pub disabled_extensions: Vec<String>,
    pub catalog: Arc<Catalog>,
    pub runtime: Arc<guest::Runtime>,
}

pub fn find(cwd: &Path) -> Option<&Path> {
    cwd.ancestors().find(|p| p.join("Bloom.toml").is_file())
}

fn workspace(root: &Path) -> Result<PathBuf> {
    for dir in root.ancestors() {
        let file = dir.join("Cargo.toml");
        if file.is_file()
            && toml::from_str::<toml::Table>(&fs::read_to_string(file)?)?.contains_key("workspace")
        {
            return Ok(dir.to_owned());
        }
    }
    Ok(root.to_owned())
}

fn within(base: &Path, path: &Path, limit: &Path) -> Result<PathBuf> {
    ensure!(
        path.is_relative(),
        "Expected relative path: {}",
        path.display()
    );
    let resolved = base
        .join(path)
        .canonicalize()
        .with_context(|| format!("Resolving {}", path.display()))?;
    ensure!(
        resolved.is_dir()
            && resolved.starts_with(limit)
            && !resolved.starts_with(limit.join("target")),
        "Invalid directory: {}",
        path.display()
    );
    Ok(resolved)
}

// Walk only ancestors of the selected manifest so nested .gitignore files
// and negations work just as they do during source discovery.
fn local_manifest(outer: &Path, dir: &Path) -> Result<PathBuf> {
    let file = dir.join("Cargo.toml");
    let target = file.clone();
    let walker = ignore::WalkBuilder::new(outer)
        .require_git(false)
        .hidden(false)
        .git_global(false)
        .git_exclude(false)
        .ignore(false)
        .parents(false)
        .filter_entry(move |entry| target.starts_with(entry.path()))
        .build();
    for entry in walker {
        let entry = entry?;
        if entry.path() == file && entry.file_type().is_some_and(|ty| ty.is_file()) {
            let doc: toml::Table = toml::from_str(&fs::read_to_string(&file)?)?;
            ensure!(
                doc.contains_key("package"),
                "Expected a package in {}",
                file.display()
            );
            return Ok(file);
        }
    }
    bail!(
        "Missing or ignored local flora manifest: {}",
        file.display()
    )
}

impl Project {
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        let config: Manifest = toml::from_str(&fs::read_to_string(root.join("Bloom.toml"))?)
            .context("Invalid Bloom.toml")?;
        let src = within(
            &root,
            config.discovery.src.as_deref().unwrap_or(Path::new(".")),
            &root,
        )?;
        let outer = workspace(&root)?;
        let mut local = BTreeMap::new();
        local.insert(
            "core".to_string(),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("flora/core/Cargo.toml"),
        );
        let mut registry = toml::Table::new();
        for (name, dep) in config.flora {
            ensure!(name != "core", "The core flora is implicit");
            ensure!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')),
                "Invalid flora name: {name}"
            );
            match dep {
                Dependency::Local { path } => {
                    let dir = within(&root, &path, &outer)?;
                    local.insert(name, local_manifest(&outer, &dir)?);
                }
                dep => {
                    registry.insert(name.clone(), registry_entry(&name, dep)?);
                }
            }
        }
        let mut paths = Vec::new();
        for (name, manifest) in local {
            paths.push((Some(name), build(&manifest, None, None)?));
        }
        let mirror = if !registry.is_empty() {
            Some(resolve_registry(&root, registry, &mut paths)?)
        } else {
            None
        };
        let (catalog, runtime) = guest::discover_named(paths)?;
        if let Some(dir) = mirror {
            let mut lock = tempfile::NamedTempFile::new_in(&root)?;
            std::io::copy(
                &mut fs::File::open(dir.path().join("Cargo.lock"))?,
                &mut lock,
            )?;
            lock.persist(root.join("Bloom.lock"))?;
        }
        Ok(Self {
            start_page: config.start_page,
            root,
            src,
            bloom: config.discovery.extensions.bloom.unwrap_or(true),
            disabled_extensions: [
                ("rs", config.discovery.extensions.rs),
                ("md", config.discovery.extensions.md),
            ]
            .into_iter()
            .filter(|(_, flag)| *flag == Some(false))
            .map(|(ext, _)| ext.to_owned())
            .collect(),
            catalog: Arc::new(catalog),
            runtime,
        })
    }
}

fn registry_entry(name: &str, dep: Dependency) -> Result<toml::Value> {
    let (package, version) = match dep {
        Dependency::Version(v) => (format!("flora-{name}"), v),
        Dependency::Registry { package, version } => (package, version),
        Dependency::Local { .. } => bail!("Expected registry dependency"),
    };
    semver::VersionReq::parse(&version).with_context(|| format!("Invalid version for {name}"))?;
    Ok(toml::Value::Table(toml::Table::from_iter([
        ("package".into(), package.into()),
        ("version".into(), version.into()),
    ])))
}

fn cargo(manifest: &Path, command: &str, args: &[&str], target: Option<&Path>) -> Result<Vec<u8>> {
    let mut cargo = Command::new("cargo");
    cargo
        .current_dir(manifest.parent().unwrap())
        .arg(command)
        .arg("--manifest-path")
        .arg(manifest)
        .args(args);
    // External projects do not inherit this checkout's Cargo configuration.
    if std::env::var_os("WASI_SDK_PATH").is_none()
        && let Some(sdk) = option_env!("BLOOM_WASI_SDK")
        && Path::new(sdk).is_dir()
    {
        cargo.env("WASI_SDK_PATH", sdk);
    }
    if let Some(target) = target {
        cargo.arg("--target-dir").arg(target);
    }
    let output = cargo.output().context("Starting Cargo")?;
    ensure!(
        output.status.success(),
        "cargo {command} failed for {}: {}",
        manifest.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

fn build(manifest: &Path, id: Option<&str>, target: Option<&Path>) -> Result<PathBuf> {
    let mut args = vec![
        "--lib",
        "--target",
        "wasm32-wasip2",
        "--message-format=json-render-diagnostics",
    ];
    if let Some(id) = id {
        args.extend(["--locked", "-p", id]);
    }
    let output = cargo(manifest, "build", &args, target)?;
    for line in output.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        #[derive(Deserialize)]
        struct Message {
            reason: String,
            package_id: Option<String>,
            manifest_path: Option<PathBuf>,
            #[serde(default)]
            filenames: Vec<PathBuf>,
        }
        let msg: Message = serde_json::from_slice(line)?;
        if msg.reason == "compiler-artifact"
            && match id {
                Some(id) => msg.package_id.as_deref() == Some(id),
                None => msg.manifest_path.as_deref() == Some(manifest),
            }
            && let Some(file) = msg
                .filenames
                .into_iter()
                .find(|p| p.extension().is_some_and(|ext| ext == "wasm"))
        {
            return Ok(file);
        }
    }
    bail!("Expected a Wasm component from {}", manifest.display())
}

fn resolve_registry(
    root: &Path,
    registry: toml::Table,
    paths: &mut Vec<(Option<String>, PathBuf)>,
) -> Result<tempfile::TempDir> {
    let target = root.join("target/bloom");
    fs::create_dir_all(&target)?;
    let dir = tempfile::tempdir_in(&target)?;
    let manifest = dir.path().join("Cargo.toml");
    let mut doc: toml::Table = toml::from_str(
        r#"
[workspace]
[package]
name = "bloom-resolution"
version = "0.0.0"
edition = "2024"
[lib]
path = "lib.rs"
"#,
    )?;
    doc.insert("dependencies".into(), registry.clone().into());
    fs::write(&manifest, toml::to_string(&doc)?)?;
    fs::write(dir.path().join("lib.rs"), "")?;
    if root.join("Bloom.lock").exists() {
        fs::copy(root.join("Bloom.lock"), dir.path().join("Cargo.lock"))?;
    }
    #[derive(Deserialize)]
    struct Metadata {
        resolve: Graph,
    }
    #[derive(Deserialize)]
    struct Graph {
        root: String,
        nodes: Vec<Node>,
    }
    #[derive(Deserialize)]
    struct Node {
        id: String,
        deps: Vec<Edge>,
    }
    #[derive(Deserialize)]
    struct Edge {
        name: String,
        pkg: String,
    }
    let data: Metadata = serde_json::from_slice(&cargo(
        &manifest,
        "metadata",
        &["--format-version", "1"],
        None,
    )?)?;
    let graph = &data.resolve;
    let root_node = graph
        .nodes
        .iter()
        .find(|n| n.id == graph.root)
        .context("Missing Cargo root")?;
    for name in registry.keys() {
        let alias = name.replace('-', "_");
        let edge = root_node
            .deps
            .iter()
            .find(|e| e.name == alias)
            .with_context(|| format!("No resolved dependency for {name}"))?;
        let id = &edge.pkg;
        let artifact = build(&manifest, Some(id), Some(&target.join("artifacts")))?;
        paths.push((Some(name.clone()), artifact));
    }
    Ok(dir)
}

//! One immutable project snapshot shared by the CLI and Meta.
use crate::{example, guest, paragraphs, project::Project};
use anyhow::{Context, Result};
use serde::Serialize;
use std::sync::Arc;
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Default, Serialize)]
pub struct Inspection {
    start_page: Option<StartPage>,
    directories: Vec<String>,
    files: BTreeMap<String, String>,
    pub outlines: Arc<guest::outlines::Index>,
    roots: Vec<Root>,
    declarations: Vec<Arc<example::Record>>,
    pub diagnostics: Vec<Issue>,
}

#[derive(Serialize)]
struct StartPage {
    address: String,
    path: String,
    target: Option<usize>,
    error: Option<String>,
}

#[derive(Serialize)]
struct Root {
    file: String,
    line: usize,
    start: usize,
    end: usize,
    first: usize,
    count: usize,
    parse: example::Parse,
}

#[derive(Serialize)]
pub struct Issue {
    file: String,
    line: usize,
    #[serde(flatten)]
    diagnostic: example::Diagnostic,
}

impl Inspection {
    pub fn valid(&self) -> bool {
        self.roots.iter().all(|r| r.parse.valid)
    }
}

impl Project {
    pub fn sources(&self, include_bloom: bool) -> Result<Inspection> {
        let mut output = Inspection::default();
        let mut outlines = guest::outlines::Index::default();
        let mut files = Vec::<PathBuf>::new();
        let top = self.src.clone();
        let target = self.root.join("target");
        let walker = ignore::WalkBuilder::new(&self.src)
            .require_git(false)
            .hidden(false)
            .git_global(false)
            .git_exclude(false)
            .ignore(false)
            .filter_entry(move |e| {
                let path = e.path();
                path != target
                    && e.file_name() != ".git"
                    && (path == top || !path.join("Bloom.toml").is_file())
            })
            .build();
        for entry in walker {
            let entry = entry?;
            if entry.file_type().is_some_and(|t| t.is_dir()) {
                let relative = entry
                    .path()
                    .strip_prefix(&self.root)?
                    .to_str()
                    .context("Expected UTF-8 path")?;
                if !relative.is_empty() {
                    output
                        .directories
                        .push(relative.replace(std::path::MAIN_SEPARATOR, "/"));
                }
            }
            if entry.file_type().is_some_and(|t| t.is_file())
                && entry
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| {
                        (include_bloom && self.bloom && ext == "bloom")
                            || (!self.disabled_extensions.iter().any(|e| e == ext)
                                && self.catalog.provider_for(ext).is_some())
                    })
            {
                files.push(entry.into_path());
            }
        }
        output.directories.sort();
        files.sort();
        for path in files {
            let file = path
                .strip_prefix(&self.root)?
                .to_str()
                .context("Expected UTF-8 path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let source = fs::read_to_string(&path).with_context(|| format!("Reading {file}"))?;
            anyhow::ensure!(
                source.len() <= u32::MAX as usize,
                "{file} exceeds the WIT span limit"
            );
            if let Some(provider) = path
                .extension()
                .and_then(|e| e.to_str())
                .and_then(|ext| self.catalog.provider_for(ext))
            {
                outlines.add(
                    self.catalog.clone(),
                    self.runtime.clone(),
                    &file,
                    provider,
                    &source,
                );
            }
            output.files.insert(file, source);
        }
        output.outlines = Arc::new(outlines);
        Ok(output)
    }

    pub fn inspect(&self) -> Result<Inspection> {
        // Discover every outline before evaluating any declaration property.
        let mut output = self.sources(true)?;
        let address = self.start_page.as_deref().unwrap_or("/");
        let (path, selector) = address
            .split_once('#')
            .map_or((address, None), |(p, s)| (p, Some(s)));
        let path = path.strip_prefix('/').unwrap_or(path);
        let directory = path.trim_end_matches('/');
        let result = if selector.is_none()
            && (directory.is_empty() || output.directories.iter().any(|d| d == directory))
        {
            Ok(None)
        } else if !output.files.contains_key(path) {
            Err(anyhow::anyhow!("Path outside the workspace snapshot"))
        } else if let Some(selector) = selector {
            output.outlines.select(path, selector).map(Some)
        } else {
            Ok(Some(0))
        };
        output.start_page = Some(StartPage {
            address: address.into(),
            path: if directory.is_empty() {
                "/".into()
            } else {
                directory.into()
            },
            target: result.as_ref().ok().copied().flatten(),
            error: result.err().map(|e| e.to_string()),
        });
        let mut offset = 0;
        for (file, source) in &output.files {
            if !file.ends_with(".bloom") {
                continue;
            }
            let newlines: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
            let line = |start: usize| newlines.partition_point(|i| *i < start) + 1;
            let file_view = guest::View::new(source);
            for r in paragraphs::ranges(source) {
                let (range, mut parse) = guest::analyze(
                    self.catalog.clone(),
                    self.runtime.clone(),
                    file_view.slice(r)?,
                    None,
                    offset,
                    &output.outlines,
                )
                .with_context(|| format!("Parsing {file}"))?;
                offset += parse.records.len() as u32;
                for mut diagnostic in parse.diagnostics.clone() {
                    let at = if diagnostic.generated.is_none() {
                        diagnostic.start += range.start;
                        diagnostic.end += range.start;
                        diagnostic.start
                    } else {
                        range.start
                    };
                    output.diagnostics.push(Issue {
                        file: file.clone(),
                        line: line(at),
                        diagnostic,
                    });
                }
                let first = output.declarations.len();
                output.declarations.append(&mut parse.declarations);
                output.roots.push(Root {
                    file: file.clone(),
                    line: line(range.start),
                    start: range.start,
                    end: range.end,
                    first,
                    count: output.declarations.len() - first,
                    parse,
                });
            }
        }
        Ok(output)
    }
}

//! One immutable project snapshot shared by the CLI and Meta.
use crate::{example, guest, paragraphs, project::Project};
use anyhow::{Context, Result};
use serde::Serialize;
use std::sync::Arc;
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Default, Serialize)]
pub struct Inspection {
    files: BTreeMap<String, String>,
    roots: Vec<Root>,
    declarations: Vec<Arc<example::Record>>,
    pub diagnostics: Vec<Issue>,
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
    pub fn inspect(&self) -> Result<Inspection> {
        let mut output = Inspection::default();
        if !self.bloom {
            return Ok(output);
        }
        let mut offset = 0;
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
            if entry.file_type().is_some_and(|t| t.is_file())
                && entry.path().extension().is_some_and(|e| e == "bloom")
            {
                files.push(entry.into_path());
            }
        }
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
            let newlines: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
            let line = |start: usize| newlines.partition_point(|i| *i < start) + 1;
            let file_view = guest::View::new(&source);
            for r in paragraphs::ranges(&source) {
                let (range, mut parse) = guest::analyze(
                    self.catalog.clone(),
                    self.runtime.clone(),
                    file_view.slice(r)?,
                    None,
                    offset,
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
            output.files.insert(file, source);
        }
        Ok(output)
    }
}

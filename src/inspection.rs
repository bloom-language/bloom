//! One immutable project snapshot shared by the CLI and Meta.
use crate::{
    example::{self, Grammar},
    guest,
    project::Project,
};
use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Default, Serialize)]
pub struct Inspection {
    files: BTreeMap<String, String>,
    roots: Vec<Root>,
    declarations: Vec<guest::DeclarationInfo>,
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

impl Project {
    pub fn inspect(&self) -> Result<Inspection> {
        let mut output = Inspection::default();
        if !self.bloom {
            return Ok(output);
        }
        let cover = Grammar::from_json(
            &json!({"name":"file","rules":{"file":{"type":"SYMBOL","name":"paragraphs[#core.top-level]"}}}),
        )?;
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
            let parsed = example::resolve_with(&self.catalog, "file", &cover, &source)
                .with_context(|| format!("Parsing {file}"))?;
            let newlines: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
            let line = |start: usize| newlines.partition_point(|i| *i < start) + 1;
            let mut issue = |d: example::Diagnostic| {
                output.diagnostics.push(Issue {
                    file: file.clone(),
                    line: line(d.start),
                    diagnostic: d,
                })
            };
            for d in parsed.display().diagnostics {
                issue(d);
            }
            // The cover rule accepts an empty list. A failed external scan can
            // therefore leave text outside every token, even without ERROR
            // nodes. Only whitespace and ordinary line comments may be gaps.
            let mut cursor = 0;
            for (start, end) in parsed
                .tree
                .nodes
                .iter()
                .filter(|n| n.context.is_some())
                .map(|n| (n.start, n.end))
                .chain(std::iter::once((source.len(), source.len())))
            {
                if let Some(at) = uncovered(&source[cursor..start]) {
                    issue(example::Diagnostic {
                        start: cursor + at,
                        end: start,
                        message: "Malformed declaration paragraph".into(),
                        candidates: vec![],
                    });
                }
                cursor = end;
            }
            for (&index, child) in &parsed.children {
                if !child.valid {
                    continue;
                }
                let range = parsed.tree.nodes[index].input_range();
                match guest::construct_at(
                    self.catalog.clone(),
                    self.runtime.clone(),
                    child.clone(),
                    Some((&file, range.start)),
                ) {
                    Ok(mut items) => {
                        let first = output.declarations.len();
                        guest::renumber(&mut items, first)?;
                        output.roots.push(Root {
                            file: file.clone(),
                            line: line(range.start),
                            start: range.start,
                            end: range.end,
                            first,
                            count: items.len(),
                            parse: child.display(),
                        });
                        output.declarations.extend(items);
                    }
                    Err(e) => issue(example::Diagnostic {
                        start: range.start,
                        end: range.end,
                        message: format!("{e:#}"),
                        candidates: vec![],
                    }),
                }
            }
            output.files.insert(file, source);
        }
        Ok(output)
    }
}

fn uncovered(gap: &str) -> Option<usize> {
    let mut rest = gap.trim_start();
    while rest.starts_with("//") && !rest.starts_with("///") {
        rest = rest.split_once('\n')?.1.trim_start();
    }
    (!rest.is_empty()).then_some(gap.len() - rest.len())
}

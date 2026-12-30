//! One immutable project snapshot shared by the CLI and Meta.
use crate::{
    guest::{self, Target},
    paragraphs,
    project::Project,
};
use anyhow::{Context, Result};
use bloom_cli_sdk::Inspection;

pub struct Snapshot {
    pub output: Inspection,
    pub workspace: Arc<guest::outlines::Workspace>,
}
use bloom_cli_sdk::outlines::RegionMode;
use bloom_cli_sdk::{Issue, Root, StartPage};
use std::sync::Arc;
use std::{fs, path::PathBuf};

impl Project {
    pub fn sources(&self, include_bloom: bool) -> Result<Snapshot> {
        let mut output = Inspection::default();
        let mut workspace = guest::outlines::Workspace::default();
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
                guest::outlines::add(
                    &mut workspace,
                    self.catalog.clone(),
                    self.runtime.clone(),
                    &file,
                    provider,
                    &source,
                );
            }
            output.files.insert(file, source);
        }
        output.outlines = workspace.index.clone();
        Ok(Snapshot {
            output,
            workspace: Arc::new(workspace),
        })
    }

    pub fn inspect(&self) -> Result<Snapshot> {
        // Discover every outline before evaluating any declaration property.
        let Snapshot {
            mut output,
            workspace,
        } = self.sources(true)?;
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
            let regions = regions(file, source, &output.outlines)?;
            if regions.is_empty() {
                continue;
            }
            let newlines: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
            let line = |start: usize| newlines.partition_point(|i| *i < start) + 1;

            for Region {
                ranges: body,
                owner,
                mode,
            } in regions
            {
                let invalid;
                let (slices, target) = match mode {
                    None => (body, Target::Standalone),
                    Some(RegionMode::Paragraphs) => (body, Target::Paragraph),
                    Some(RegionMode::Invalid(message)) => (body, Target::Invalid(message)),
                    Some(RegionMode::Selected(span)) => {
                        let selector = &source[span.clone()];
                        invalid = guest::selector_error(&self.catalog, selector);
                        if let Some(message) = &invalid {
                            (vec![span.clone()], Target::Invalid(message))
                        } else {
                            (body, Target::Selected(selector))
                        }
                    }
                };
                let body: String = slices.iter().map(|r| &source[r.clone()]).collect();
                let view = guest::View::new(&body);
                let mut pending = Vec::new();
                if matches!(target, Target::Invalid(_)) {
                    pending.push(0..body.len());
                } else {
                    pending = paragraphs::ranges(&body);
                    pending.reverse();
                }
                while let Some(input) = pending.pop() {
                    let (range, mut parse) = guest::analyze(
                        self.catalog.clone(),
                        self.runtime.clone(),
                        view.slice(input.clone())?,
                        target,
                        offset,
                        &workspace,
                    )
                    .with_context(|| format!("Parsing {file}"))?;
                    if matches!(target, Target::Selected(_)) && range.end < input.end {
                        anyhow::ensure!(range.end > input.start, "Empty declaration in {file}");
                        let rest = body[range.end..input.end].trim_start();
                        if !rest.is_empty() {
                            pending.push(input.end - rest.len()..input.end);
                        }
                    }
                    let source_ranges = bloom_cli_sdk::source_ranges(&slices, range)?;
                    let start = source_ranges[0].start;
                    let end = source_ranges.last().unwrap().end;
                    offset += parse.records.len() as u32;
                    for mut diagnostic in parse.diagnostics.clone() {
                        let at = if diagnostic.generated.is_none() {
                            let spans = bloom_cli_sdk::source_ranges(
                                &source_ranges,
                                diagnostic.start..diagnostic.end,
                            )?;
                            diagnostic.start = spans[0].start;
                            diagnostic.end = spans.last().unwrap().end;
                            diagnostic.start
                        } else {
                            start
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
                        owner,
                        file: file.clone(),
                        line: line(start),
                        start,
                        end,
                        source_ranges,
                        first,
                        count: output.declarations.len() - first,
                        parse,
                    });
                }
            }
        }
        Ok(Snapshot { output, workspace })
    }
}

struct Region<'a> {
    ranges: Vec<std::ops::Range<usize>>,
    owner: Option<usize>,
    mode: Option<&'a RegionMode>,
}

// Outline traversal is preorder, whereas declarations follow source order.
fn regions<'a>(
    file: &str,
    source: &str,
    index: &'a guest::outlines::Index,
) -> Result<Vec<Region<'a>>> {
    if file.ends_with(".bloom") {
        return Ok(vec![Region {
            ranges: std::iter::once(0..source.len()).collect(),
            owner: None,
            mode: None,
        }]);
    }
    let mut regions = vec![];
    if let Some(outline) = index.files.get(file) {
        for (owner, item) in outline.items.iter().enumerate() {
            // Embedded providers describe examples for browsing. Only
            // the file provider contributes roots to the workspace.
            if item.provider != outline.items[0].provider {
                continue;
            }
            for region in &item.regions {
                regions.push(Region {
                    ranges: region.ranges.clone(),
                    owner: Some(owner),
                    mode: Some(&region.mode),
                });
            }
        }
    }
    regions.sort_by_key(|r| r.ranges[0].start);
    anyhow::ensure!(
        regions
            .windows(2)
            .all(|pair| pair[0].ranges.last().unwrap().end <= pair[1].ranges[0].start),
        "Overlapping declaration regions in {file}"
    );
    Ok(regions)
}

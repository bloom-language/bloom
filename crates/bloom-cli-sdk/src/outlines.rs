//! Source outlines and workspace-relative selector resolution.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::Range};

#[derive(Debug, Serialize, Deserialize)]
pub struct Attachment {
    pub kind: AttachmentKind,
    pub range: Range<usize>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AttachmentKind {
    StandaloneComment,
    Comment,
    Annotation,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: crate::Severity,
    pub message: String,
    pub range: Range<usize>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fingerprints {
    pub scheme: String,
    pub own: String,
    pub structural: String,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Address {
    pub path: String,
    pub selector: Vec<Step>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Reference {
    #[serde(rename = "$outline")]
    pub address: Address,
    #[serde(flatten)]
    pub resolution: Resolution,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Resolution {
    Resolved { target: usize },
    Unresolved { error: String },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Label {
    Named(Vec<String>),
    Hash(String),
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Step {
    pub kind: String,
    pub label: Label,
    pub ordinal: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum RegionMode {
    Paragraphs,
    /// Absolute range of the selector in the original file.
    Selected(Range<usize>),
    Invalid(String),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct DeclarationRegion {
    pub ranges: Vec<Range<usize>>,
    pub mode: RegionMode,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Item {
    /// Only this item's contributions, in absolute UTF-8 bytes.
    pub regions: Vec<DeclarationRegion>,
    pub name_span: Option<Range<usize>>,
    pub attachments: Vec<Attachment>,
    pub diagnostics: Vec<Diagnostic>,
    pub fingerprints: Option<Fingerprints>,
    pub provider: String,
    pub kind: String,
    pub name: Option<Vec<String>>,
    pub selector: Vec<Step>,
    pub parent: Option<usize>,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub content_hash: String,
    pub identity_hash: String,
}
#[derive(Default, Debug, Deserialize, Serialize)]
pub struct File {
    pub items: Vec<Item>,
    pub error: Option<String>,
}
#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Index {
    pub files: BTreeMap<String, File>,
}

impl Index {
    pub fn item(&self, path: &str, target: usize) -> Result<&Item> {
        self.files
            .get(path)
            .and_then(|f| f.items.get(target))
            .context("Outline item not found")
    }
    pub fn follow(&self, reference: &Reference) -> Result<&Item> {
        match &reference.resolution {
            Resolution::Resolved { target } => self.item(&reference.address.path, *target),
            Resolution::Unresolved { error } => anyhow::bail!("{error}"),
        }
    }
    /// Parse the manifest spelling, then use the same lookup as typed properties.
    pub fn select(&self, path: &str, mut text: &str) -> Result<usize> {
        let mut steps = Vec::new();
        loop {
            let split = text
                .find(['[', '@', '/'])
                .context("Expected an outline label")?;
            let kind = &text[..split];
            ensure!(
                !kind.is_empty() && !kind.contains(['#', ']']),
                "Invalid outline kind"
            );
            let rest = &text[split..];
            let (label, tail) = if let Some(named) = rest.strip_prefix('[') {
                let (parts, tail) = named.split_once(']').context("Unclosed outline label")?;
                let names = parts
                    .split('/')
                    .map(|part| {
                        ensure!(
                            !part.is_empty() && !part.contains('['),
                            "Invalid outline name"
                        );
                        for (i, _) in part.match_indices('%') {
                            ensure!(
                                part.as_bytes()
                                    .get(i + 1..i + 3)
                                    .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit)),
                                "Invalid selector escape"
                            );
                        }
                        Ok(percent_encoding::percent_decode_str(part)
                            .decode_utf8()?
                            .into_owned())
                    })
                    .collect::<Result<Vec<_>>>()?;
                (Label::Named(names), tail)
            } else {
                let hash = rest
                    .strip_prefix('@')
                    .context("Expected a named or anonymous label")?;
                let end = hash.find(['#', '/']).unwrap_or(hash.len());
                ensure!(
                    end > 0 && hash[..end].bytes().all(|b| b.is_ascii_hexdigit()),
                    "Invalid anonymous label"
                );
                (Label::Hash(hash[..end].into()), &hash[end..])
            };
            let (suffix, next) = tail
                .split_once('/')
                .map_or((tail, None), |(s, n)| (s, Some(n)));
            let ordinal = if suffix.is_empty() {
                None
            } else {
                let n = suffix
                    .strip_prefix('#')
                    .context("Invalid selector suffix")?;
                ensure!(n.bytes().all(|b| b.is_ascii_digit()), "Invalid ordinal");
                let n = n.parse::<u32>().context("Invalid ordinal")?;
                ensure!(n != 0, "Expected a one-based ordinal");
                Some(n)
            };
            steps.push(Step {
                kind: kind.into(),
                label,
                ordinal,
            });
            let Some(next) = next else { break };
            text = next;
        }
        self.resolve(path, &steps)
    }

    pub fn resolve(&self, path: &str, selector: &[Step]) -> Result<usize> {
        let file = self
            .files
            .get(path)
            .context("No outline for this workspace path")?;
        if let Some(error) = &file.error {
            anyhow::bail!("{error}");
        }
        let mut parent = 0;
        for step in selector {
            let mut matches = file.items.iter().enumerate().filter(|(_, item)| {
                item.parent == Some(parent)
                    && item.selector.last().is_some_and(|s| {
                        s.kind == step.kind
                            && s.label == step.label
                            && (step.ordinal.is_none() || step.ordinal == s.ordinal)
                    })
            });
            let (index, _) = matches.next().context("Outline item not found")?;
            ensure!(
                matches.next().is_none(),
                "Ambiguous outline item, specify an ordinal"
            );
            parent = index;
        }
        Ok(parent)
    }
}

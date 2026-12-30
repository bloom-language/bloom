//! Shared Rust model for Bloom CLI output and Meta snapshots.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};
mod catalog;
pub mod outlines;
pub use catalog::*;

/// Identifies a declaration within one snapshot, including anonymous declarations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeclarationId(pub u32);
/// Identifies a generated source within its root parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Flora-defined fields in presentation order.
pub type Properties = indexmap::IndexMap<String, Property>;
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Property {
    Declaration {
        #[serde(rename = "$declaration")]
        id: DeclarationId,
    },
    Outline(outlines::Reference),
    Null,
    Bool(bool),
    Number(serde_json::Number),
    String(String),
    List(Vec<Property>),
    Object(Properties),
}

impl Property {
    pub fn as_outline(&self) -> Option<&outlines::Reference> {
        if let Self::Outline(r) = self {
            Some(r)
        } else {
            None
        }
    }
    pub fn as_declaration(&self) -> Option<DeclarationId> {
        if let Self::Declaration { id } = self {
            Some(*id)
        } else {
            None
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Self::String(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn as_list(&self) -> Option<&[Self]> {
        if let Self::List(items) = self {
            Some(items)
        } else {
            None
        }
    }
    pub fn as_object(&self) -> Option<&Properties> {
        if let Self::Object(fields) = self {
            Some(fields)
        } else {
            None
        }
    }
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Request {
    pub kind: String,
    pub source: String,
}

#[derive(Default, Debug, Deserialize, Serialize)]
pub struct Parse {
    pub valid: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// Preorder of logical buds. A syntax-only item lives in records.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub declarations: Vec<Arc<Record>>,
    /// All reachable records, including syntax and property links outside the bud tree.
    pub records: Vec<Arc<Record>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Diagnostic {
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub level: Severity,
    pub candidates: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generated: Option<SourceId>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Record {
    pub identity: DeclarationId,
    pub kind: String,
    pub parent: Option<DeclarationId>,
    pub name: Option<String>,
    pub context: Option<String>,
    pub contents: String,
    pub properties: Properties,
    pub partial: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub syntax: Vec<Element>,
    pub buds: Vec<DeclarationId>,
    pub alternatives: Vec<DeclarationId>,
    pub generated: Option<Generated>,
    pub start: usize,
    pub end: usize,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Generated {
    pub source_id: SourceId,
    pub source: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Element {
    Token {
        start: usize,
        end: usize,
        capture: String,
    },
    Embedded {
        start: usize,
        end: usize,
        embedded: DeclarationId,
    },
}

#[derive(Default, Debug, Deserialize, Serialize)]
pub struct Inspection {
    pub start_page: Option<StartPage>,
    pub directories: Vec<String>,
    pub files: BTreeMap<String, String>,
    pub outlines: Arc<outlines::Index>,
    pub roots: Vec<Root>,
    pub declarations: Vec<Arc<Record>>,
    pub diagnostics: Vec<Issue>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct StartPage {
    pub address: String,
    pub path: String,
    pub target: Option<usize>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Root {
    /// Index of the enclosing outline item within this file, if any.
    pub owner: Option<usize>,
    /// Original file slices in parse order. Offsets in the parse refer to
    /// their concatenation, while start..end encloses the physical text.
    pub source_ranges: Vec<std::ops::Range<usize>>,
    pub file: String,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub first: usize,
    pub count: usize,
    pub parse: Parse,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Issue {
    pub file: String,
    pub line: usize,
    #[serde(flatten)]
    pub diagnostic: Diagnostic,
}

impl Inspection {
    pub fn valid(&self) -> bool {
        self.roots.iter().all(|r| r.parse.valid)
    }

    /// Resolve a file or a selector such as `src/lib.rs#impl[Config]/fn[load]`.
    pub fn outline(&self, address: &str) -> anyhow::Result<&outlines::Item> {
        let address = address.strip_prefix('/').unwrap_or(address);
        let (path, target) = match address.split_once('#') {
            Some((path, selector)) => (path, self.outlines.select(path, selector)?),
            None => (address, self.outlines.resolve(address, &[])?),
        };
        self.outlines.item(path, target)
    }
}
impl Parse {
    pub fn record(&self, id: DeclarationId) -> Option<&Record> {
        self.records
            .iter()
            .find(|r| r.identity == id)
            .map(AsRef::as_ref)
    }
}

impl Element {
    pub fn embedded(&self) -> Option<DeclarationId> {
        match self {
            Self::Embedded { embedded, .. } => Some(*embedded),
            _ => None,
        }
    }
    pub fn capture(&self) -> Option<&str> {
        match self {
            Self::Token { capture, .. } => Some(capture),
            _ => None,
        }
    }
}

impl Root {
    /// Recover the exact input given to the declaration parser.
    pub fn source(&self, file: &str) -> anyhow::Result<String> {
        use anyhow::Context;
        let mut text = String::new();
        for r in &self.source_ranges {
            text.push_str(file.get(r.clone()).context("Invalid source range")?);
        }
        Ok(text)
    }
}

/// Project a half-open range in concatenated input back to physical file
/// slices. A zero-width diagnostic at a join belongs to the following slice.
pub fn source_ranges(
    slices: &[std::ops::Range<usize>],
    local: std::ops::Range<usize>,
) -> anyhow::Result<Vec<std::ops::Range<usize>>> {
    anyhow::ensure!(local.start <= local.end, "Reversed source range");
    let mut offset = 0;
    let mut result = Vec::new();
    for (i, slice) in slices.iter().enumerate() {
        let next = offset + slice.len();
        if local.is_empty()
            && (local.start < next || (local.start == next && i + 1 == slices.len()))
        {
            let pos = slice.start + (local.start - offset);
            result.push(pos..pos);
            break;
        }
        let start = local.start.max(offset);
        let end = local.end.min(next);
        if start < end {
            result.push(slice.start + (start - offset)..slice.start + (end - offset));
        }
        offset = next;
        if !local.is_empty() && offset >= local.end {
            break;
        }
    }
    anyhow::ensure!(
        !result.is_empty() && (local.is_empty() || offset >= local.end),
        "Range outside source"
    );
    Ok(result)
}

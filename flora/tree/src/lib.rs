//! Shared JSON schema. All offsets are UTF-8 bytes relative to this tree.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tree {
    pub source: String,
    pub nodes: Vec<Node>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// For a qualified directive the selected input excludes its fences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<std::ops::Range<usize>>,
    pub context: Option<String>,
    pub depth: usize,
    pub kind: String,
    pub field: Option<String>,
    pub named: bool,
    pub start: usize,
    pub end: usize,
    pub error: bool,
    pub missing: bool,
}

impl Node {
    pub fn input_range(&self) -> std::ops::Range<usize> {
        self.body.clone().unwrap_or(self.start..self.end)
    }
}

impl Tree {
    pub fn text(&self, node: &Node) -> &str {
        &self.source[node.start..node.end]
    }

    pub fn direct(&self, kind: &str) -> Option<&str> {
        self.nodes
            .iter()
            .find(|n| n.depth == 1 && n.named && n.kind == kind)
            .map(|n| self.text(n))
    }

    pub fn embedded(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(|n| n.target.is_some())
    }

    /// Paths count every direct child, including punctuation.
    pub fn at_path(&self, path: &[u32]) -> Option<usize> {
        let mut i = 0;
        for &child in path {
            let depth = self.nodes.get(i)?.depth;
            i = self
                .nodes
                .iter()
                .enumerate()
                .skip(i + 1)
                .take_while(|(_, n)| n.depth > depth)
                .filter(|(_, n)| n.depth == depth + 1)
                .nth(child as usize)?
                .0;
        }
        Some(i)
    }
}

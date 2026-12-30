//! Grammar-backed source outlines. Ranges are UTF-8 bytes in the original input.
use std::ops::Range;
use tree_sitter::{Node, Parser};
mod hash;
mod rust;
pub use rust::Rust;

#[derive(Debug)]
pub struct Item {
    pub kind: &'static str,
    pub name: Option<Vec<String>>,
    pub name_span: Option<Range<usize>>,
    pub range: Range<usize>,
    pub attachments: Vec<Attachment>,
    pub diagnostics: Vec<(Range<usize>, String)>,
    pub children: Vec<Item>,
    pub own: String,
    pub structural: String,
}

#[derive(Debug)]
pub struct Attachment {
    pub kind: AttachmentKind,
    pub range: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Annotation,
    Comment,
    /// Retained by the enclosing scope without a following item.
    StandaloneComment,
}

impl Item {
    fn new(
        kind: &'static str,
        range: Range<usize>,
        name: Option<(Vec<String>, Range<usize>)>,
    ) -> Self {
        let (name, name_span) = name.unzip();
        Self {
            kind,
            name,
            name_span,
            range,
            attachments: vec![],
            diagnostics: vec![],
            children: vec![],
            own: String::new(),
            structural: String::new(),
        }
    }
}

/// A profile extracts selectable items from a recovered syntax tree.
pub trait Language {
    const SCHEME: &'static str;
    fn grammar() -> tree_sitter::Language;
    fn extract(source: &str, root: Node<'_>) -> Item;
}

pub fn outline<L: Language>(source: &str) -> Result<Item, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&L::grammar())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(source, None)
        .ok_or("Parser produced no tree")?;
    Ok(L::extract(source, tree.root_node()))
}

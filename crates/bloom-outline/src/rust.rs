//! Rust item names and comment conventions adapted from trust-but-verify.
use super::*;

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

/// Names an impl by its syntactic self type and optional trait path.
fn impl_name(node: Node<'_>, source: &str) -> Option<(Vec<String>, std::ops::Range<usize>)> {
    let self_type = node.child_by_field_name("type")?;
    let name = text(self_type, source).to_owned();
    // The name begins at whichever of the trait and self type comes first.
    Some(match node.child_by_field_name("trait") {
        Some(path) => (
            vec![name, text(path, source).to_owned()],
            path.start_byte()..self_type.end_byte(),
        ),
        None => (vec![name], self_type.byte_range()),
    })
}

/// Names an extern block by its ABI string, `Rust` when absent.
fn extern_name(node: Node<'_>, source: &str) -> Option<(Vec<String>, std::ops::Range<usize>)> {
    let mut cursor = node.walk();
    let modifier = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "extern_modifier")?;
    let mut cursor = modifier.walk();
    if let Some(literal) = modifier
        .named_children(&mut cursor)
        .find(|child| child.kind() == "string_literal")
    {
        let mut cursor = literal.walk();
        let content = literal
            .named_children(&mut cursor)
            .find(|child| child.kind() == "string_content")
            .map_or_else(String::new, |content| text(content, source).to_owned());
        Some((vec![content], literal.byte_range()))
    } else {
        Some((vec!["Rust".to_owned()], modifier.byte_range()))
    }
}

/// Whether a grammar node sits directly in an item list.
fn in_item_list(node: Node<'_>) -> bool {
    node.parent()
        .is_some_and(|parent| matches!(parent.kind(), "source_file" | "declaration_list"))
}

/// Whether a macro invocation is an item rather than an expression.
fn item_macro(node: Node<'_>) -> bool {
    in_item_list(node)
        || node
            .parent()
            .is_some_and(|parent| parent.kind() == "expression_statement" && in_item_list(parent))
}

fn is_comment(node: Node<'_>, _source: &str) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// Whether a comment has the given doc comment marker child.
fn has_marker(node: Node<'_>, marker: &str) -> bool {
    let mut cursor = node.walk();
    is_comment(node, "")
        && node
            .children(&mut cursor)
            .any(|child| child.kind() == marker)
}

/// Doc comments, outer and inner, are hashed.
fn is_doc_comment(node: Node<'_>, _source: &str) -> bool {
    has_marker(node, "outer_doc_comment_marker") || has_marker(node, "inner_doc_comment_marker")
}

/// Inner doc comments document the item enclosing them, and their prose is
/// hashed in its own group, apart from outer doc comments.
fn is_inner_doc_comment(node: Node<'_>) -> bool {
    has_marker(node, "inner_doc_comment_marker")
}

/// A doc comment's prose group, inner or outer, and its text without the
/// `///`, `//!`, `/**`, `/*!`, and `*/` delimiters or the leading `*` of a
/// block comment's continuation lines.
fn doc_prose(node: Node<'_>, body: &str) -> (&'static str, String) {
    let group = if is_inner_doc_comment(node) {
        "inner_doc_comment"
    } else {
        "outer_doc_comment"
    };
    let prose = if let Some(line) = body.strip_prefix("//") {
        line.strip_prefix(['/', '!']).unwrap_or(line).to_owned()
    } else {
        let inner = body.strip_prefix("/*").unwrap_or(body);
        let inner = inner.strip_suffix("*/").unwrap_or(inner);
        let inner = inner.strip_prefix(['*', '!']).unwrap_or(inner);
        let mut lines = inner.lines();
        let first = lines.next().unwrap_or("").to_owned();
        lines.fold(first, |mut prose, line| {
            let line = line.trim_start();
            prose.push('\n');
            prose.push_str(line.strip_prefix('*').unwrap_or(line));
            prose
        })
    };
    (group, prose)
}

pub struct Rust;

impl Language for Rust {
    const SCHEME: &'static str = "bloom.rust.structural.v1";
    fn grammar() -> tree_sitter::Language {
        tree_sitter_rust::LANGUAGE.into()
    }
    fn extract(source: &str, root: Node<'_>) -> Item {
        let mut file = Item::new("file", 0..source.len(), None);
        visit(root, source, &mut file, &mut vec![]);
        file
    }
}

fn item(node: Node<'_>, source: &str) -> Option<Item> {
    let kind = match node.kind() {
        "function_item" | "function_signature_item" => "fn",
        "struct_item" => "struct",
        "union_item" => "union",
        "field_declaration" => "field",
        "enum_item" => "enum",
        "enum_variant" => "variant",
        "trait_item" => "trait",
        "impl_item" => "impl",
        "mod_item" => "mod",
        "macro_definition" => "macro",
        "macro_invocation" if item_macro(node) => "macro",
        "const_item" => "const",
        "static_item" => "static",
        "type_item" | "associated_type" => "type",
        "foreign_mod_item" => "extern",
        "extern_crate_declaration" => "extern-crate",
        "use_declaration" => "use",
        _ if node.is_named()
            && node
                .parent()
                .is_some_and(|p| p.kind() == "ordered_field_declaration_list")
            && !matches!(node.kind(), "visibility_modifier" | "attribute_item") =>
        {
            "field"
        }
        _ => return None,
    };
    let name = match kind {
        "impl" => impl_name(node, source),
        "extern" => extern_name(node, source),
        _ => node
            .child_by_field_name("name")
            .map(|n| (vec![text(n, source).into()], n.byte_range())),
    };
    Some(Item::new(kind, node.byte_range(), name))
}

#[derive(Default)]
struct Digests {
    own: hash::Encoder,
    full: hash::Encoder,
}

impl Digests {
    fn both(&mut self, f: impl Fn(&mut hash::Encoder)) {
        f(&mut self.own);
        f(&mut self.full);
    }
    fn attachment(&mut self, n: Node<'_>, source: &str, owner: &mut Item, prefix: bool) {
        let annotation = !is_comment(n, source);
        owner.attachments.push(Attachment {
            kind: if annotation {
                AttachmentKind::Annotation
            } else if prefix || is_inner_doc_comment(n) {
                AttachmentKind::Comment
            } else {
                AttachmentKind::StandaloneComment
            },
            range: n.byte_range(),
        });
        if annotation {
            self.both(|h| {
                h.kind(n.kind());
                h.token(text(n, source));
                h.end();
            });
        } else if is_doc_comment(n, source) {
            let (group, prose) = doc_prose(n, text(n, source));
            self.both(|h| h.prose(group, &prose));
        }
    }
}

// Encode local syntax once, inserting child fingerprints only into the full digest.
fn visit<'a>(node: Node<'a>, source: &str, owner: &mut Item, prefix: &mut Vec<Node<'a>>) {
    let mut hashes = Digests::default();
    if let Some(first) = prefix.first() {
        owner.range.start = first.start_byte();
    }
    for n in prefix.drain(..) {
        hashes.attachment(n, source, owner, true);
    }
    syntax(node, source, owner, &mut hashes);
    owner.own = hashes.own.finish();
    owner.structural = hashes.full.finish();
}

fn syntax(node: Node<'_>, source: &str, owner: &mut Item, hashes: &mut Digests) {
    if node.is_missing() || node.is_error() {
        let message = if node.is_missing() {
            format!("Missing {}", node.kind())
        } else {
            "Invalid Rust syntax".into()
        };
        owner.diagnostics.push((node.byte_range(), message));
    }
    hashes.both(|h| h.kind(node.kind()));
    if node.child_count() == 0 {
        hashes.both(|h| h.token(text(node, source)));
    }
    let mut pending: Vec<Node<'_>> = vec![];
    let mut item_started = false;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        // Before the first outer attribute, a blank line ends the leading
        // comment group. After it, even separated comments are inside the item.
        if !item_started && let Some(last) = pending.last() {
            let end = last.end_position();
            let next_line = end.row + usize::from(end.column != 0);
            if child.start_position().row > next_line {
                for n in pending.drain(..) {
                    hashes.attachment(n, source, owner, false);
                }
            }
        }
        let comment = is_comment(child, source);
        let outer_doc = has_marker(child, "outer_doc_comment_marker");
        if child.kind() == "attribute_item"
            || (comment
                && !is_inner_doc_comment(child)
                && (item_started
                    || outer_doc
                    || source[..child.start_byte()]
                        .rsplit('\n')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .is_empty()))
        {
            item_started |= outer_doc || child.kind() == "attribute_item";
            pending.push(child);
            continue;
        }
        item_started = false;
        if let Some(mut next) = item(child, source) {
            visit(child, source, &mut next, &mut pending);
            hashes.full.kind("child");
            hashes.full.token(&next.structural);
            hashes.full.end();
            owner.children.push(next);
            continue;
        }
        for n in pending.drain(..) {
            hashes.attachment(n, source, owner, false);
        }
        if comment || child.kind() == "inner_attribute_item" {
            hashes.attachment(child, source, owner, false);
        } else {
            syntax(child, source, owner, hashes);
        }
    }
    for n in pending {
        hashes.attachment(n, source, owner, false);
    }
    hashes.both(|h| h.end());
}

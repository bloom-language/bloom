//! Compact views of the public CLI response. Keep request-local IDs out of
//! snapshots, but check the links they encode before rendering the tree.
use super::Output;
use expect_test::Expect;
use serde::Deserialize;
use std::{collections::HashSet, fmt::Write};

#[derive(Deserialize)]
struct Declarations {
    declarations: Vec<Declaration>,
}

#[derive(Deserialize)]
struct Declaration {
    identity: u32,
    parent: Option<u32>,
    kind: String,
    name: Option<String>,
    contents: String,
    buds: Vec<u32>,
}

#[derive(Deserialize)]
struct Parses {
    parses: Vec<Parse>,
}

#[derive(Deserialize)]
struct Parse {
    row: usize,
    parent_row: Option<usize>,
    grammar: String,
    start: usize,
    end: usize,
}

impl Output {
    pub fn expect_declarations(&self, expected: Expect) -> &Self {
        let Declarations { declarations } =
            serde_json::from_str(&self.stdout).expect("expected CLI declarations");
        let mut text = String::new();
        let mut seen = HashSet::new();
        let mut pending = Vec::new();
        for decl in declarations {
            assert!(seen.insert(decl.identity), "duplicate declaration identity");
            let depth = match pending.pop() {
                Some((parent, bud, depth)) => {
                    assert_eq!(decl.identity, bud, "declarations must follow bud order");
                    assert_eq!(decl.parent, Some(parent), "inconsistent parent");
                    depth
                }
                None => {
                    assert_eq!(decl.parent, None, "unexpected child");
                    0
                }
            };
            let indent = "    ".repeat(depth);
            write!(text, "{indent}{}", decl.kind).unwrap();
            if let Some(name) = decl.name {
                write!(text, " {name}").unwrap();
            }
            text.push('\n');
            // Container contents often repeat the entire embedded source.
            if decl.buds.is_empty() {
                for line in decl.contents.lines() {
                    if line.is_empty() {
                        writeln!(text, "{indent}    |").unwrap();
                    } else {
                        writeln!(text, "{indent}    | {line}").unwrap();
                    }
                }
            }
            for bud in decl.buds.into_iter().rev() {
                pending.push((decl.identity, bud, depth + 1));
            }
        }
        assert!(pending.is_empty(), "missing declarations for {pending:?}");
        expected.assert_eq(&text);
        self
    }

    pub fn expect_parses(&self, expected: Expect) -> &Self {
        let Parses { parses } = serde_json::from_str(&self.stdout).expect("expected CLI parses");
        let mut text = String::new();
        let mut ancestors = Vec::new();
        let mut previous = None;
        for parse in parses {
            assert!(
                previous.is_none_or(|row| row < parse.row),
                "invalid parse row order"
            );
            previous = Some(parse.row);
            while ancestors.last().copied() != parse.parent_row {
                ancestors.pop().expect("parse parent is not an ancestor");
            }
            let indent = "    ".repeat(ancestors.len());
            writeln!(
                text,
                "{indent}{} {}..{}",
                parse.grammar, parse.start, parse.end
            )
            .unwrap();
            ancestors.push(parse.row);
        }
        expected.assert_eq(&text);
        self
    }
}

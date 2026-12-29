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
        fn visit(
            text: &mut String,
            records: &[serde_json::Value],
            row: &serde_json::Value,
            depth: usize,
        ) {
            let indent = "    ".repeat(depth);
            writeln!(
                text,
                "{indent}{} {}..{}",
                row["kind"].as_str().unwrap(),
                row["start"],
                row["end"]
            )
            .unwrap();
            for element in row["syntax"].as_array().unwrap() {
                if let Some(id) = element.get("embedded") {
                    let child = records.iter().find(|r| r["identity"] == *id).unwrap();
                    assert_eq!(child["parent"], row["identity"]);
                    visit(text, records, child, depth + 1);
                }
            }
        }
        let result = self.json().unwrap();
        let records = result["records"].as_array().unwrap();
        let mut text = String::new();
        visit(&mut text, records, &records[0], 0);
        expected.assert_eq(&text);
        self
    }
}

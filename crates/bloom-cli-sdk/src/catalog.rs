use anyhow::{Context, Result, ensure};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
#[derive(Debug, Deserialize, Serialize)]
pub struct Grammar {
    pub rules: IndexMap<String, Rule>,
    #[serde(flatten)]
    pub metadata: IndexMap<String, crate::Property>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Rule {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Box<Rule>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<Rule>>,
    #[serde(flatten)]
    pub attributes: IndexMap<String, crate::Property>,
}

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct Catalog {
    pub flora: BTreeSet<String>,
    pub kinds: BTreeMap<String, Kind>,
    pub outline_providers: BTreeMap<String, BTreeSet<String>>,
    pub contexts: BTreeMap<String, ContextInfo>,
}
#[derive(Debug, Deserialize, Serialize, Default)]
pub struct Kind {
    pub supports: BTreeSet<String>,
    pub grammar: Option<Grammar>,
    pub uses: BTreeSet<String>,
}
#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ContextInfo {
    pub implicit: bool,
    pub options: Vec<OptionInfo>,
    pub supported_by: BTreeSet<String>,
    pub used_by: BTreeSet<String>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct OptionInfo {
    pub name: String,
    pub required: bool,
    pub description: String,
}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
}

impl Catalog {
    pub fn has_flora(&self, name: &str) -> bool {
        self.flora.contains(name)
    }

    pub fn add_flora(&mut self, owner: &str) -> Result<()> {
        ensure!(
            identifier(owner) && self.flora.insert(owner.into()),
            "Invalid or duplicate flora: {owner}"
        );
        Ok(())
    }
    pub fn add_provider(&mut self, owner: &str, name: &str, extensions: Vec<String>) -> Result<()> {
        let id = format!("{owner}.{name}");
        ensure!(
            identifier(name) && !self.outline_providers.contains_key(&id),
            "Invalid or duplicate outline provider: {id}"
        );
        let mut set = BTreeSet::new();
        for ext in extensions {
            ensure!(
                identifier(&ext) && ext != "bloom" && set.insert(ext.clone()),
                "Invalid extension {ext} for {id}"
            );
            if let Some((other, _)) = self
                .outline_providers
                .iter()
                .find(|(_, tags)| tags.contains(&ext))
            {
                anyhow::bail!("Conflicting outline providers for .{ext}: {other}, {id}");
            }
        }
        self.outline_providers.insert(id, set);
        Ok(())
    }
    pub fn provider_for(&self, ext: &str) -> Option<&str> {
        self.outline_providers
            .iter()
            .find(|(_, exts)| exts.contains(ext))
            .map(|(id, _)| id.as_str())
    }
    pub fn add_context(&mut self, owner: &str, name: &str, context: ContextInfo) -> Result<()> {
        let id = format!("{owner}.{name}");
        ensure!(
            name.split('.').all(identifier) && self.contexts.insert(id.clone(), context).is_none(),
            "Invalid or duplicate context: {id}"
        );
        Ok(())
    }
    pub fn add_kind(&mut self, owner: &str, name: &str, mut kind: Kind) -> Result<()> {
        let id = format!("{owner}.{name}");
        self.add_context(
            owner,
            name,
            ContextInfo {
                implicit: true,
                ..Default::default()
            },
        )?;
        kind.supports.insert(id.clone());
        if let Some(grammar) = &kind.grammar {
            for rule in grammar.rules.values() {
                references(rule, &mut kind.uses);
            }
        }
        self.kinds.insert(id, kind);
        Ok(())
    }

    // Resolve only after all flora have registered, regardless of load order.
    pub fn link(&mut self) -> Result<()> {
        for (id, kind) in &self.kinds {
            for target in kind.supports.union(&kind.uses) {
                let ctx = self
                    .contexts
                    .get_mut(target)
                    .with_context(|| format!("{id} references missing context #{target}"))?;
                if kind.supports.contains(target) {
                    ensure!(
                        !ctx.implicit || id == target,
                        "{id} cannot support singleton #{target}"
                    );
                    ctx.supported_by.insert(id.clone());
                }
                if kind.uses.contains(target) {
                    ctx.used_by.insert(id.clone());
                }
            }
        }
        Ok(())
    }
}

fn references(node: &Rule, uses: &mut BTreeSet<String>) {
    if node.kind == "SYMBOL"
        && let Some(target) = node
            .name
            .as_deref()
            .and_then(|s| s.strip_prefix("paragraphs[#")?.strip_suffix(']'))
    {
        uses.insert(target.into());
    }
    if let Some(children) = &node.members {
        for child in children {
            references(child, uses);
        }
    }
    if let Some(child) = &node.content {
        references(child, uses);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_symbol_references_create_context_edges() -> Result<()> {
        let mut catalog = Catalog::default();
        let kind = Kind {
            grammar: serde_json::from_str(
                r#"{"rules":{"body":{"type":"REPEAT","content":{"type":"SEQ","members":[
                {"type":"STRING","value":"paragraphs[#other.literal]"},
                {"type":"SYMBOL","name":"paragraphs[#other.code]"}
            ]}}}}"#,
            )?,
            ..Default::default()
        };
        catalog.add_kind("example", "module.item", kind)?;
        assert!(
            catalog
                .link()
                .unwrap_err()
                .to_string()
                .contains("other.code")
        );
        catalog.add_context("other", "code", ContextInfo::default())?;
        catalog.link()?;
        let ctx = &catalog.contexts["other.code"];
        assert!(ctx.supported_by.is_empty());
        assert_eq!(ctx.used_by, BTreeSet::from(["example.module.item".into()]));
        Ok(())
    }

    #[test]
    fn foreign_kinds_cannot_join_a_singleton_context() -> Result<()> {
        let mut catalog = Catalog::default();
        for name in ["a", "b"] {
            catalog.add_kind(
                name,
                "item",
                Kind {
                    grammar: serde_json::from_str(
                        r#"{"rules":{"item":{"type":"STRING","value":"item"}}}"#,
                    )?,
                    supports: BTreeSet::from(["a.item".into()]),
                    ..Default::default()
                },
            )?;
        }
        assert!(
            catalog
                .link()
                .unwrap_err()
                .to_string()
                .contains("singleton")
        );
        Ok(())
    }
}

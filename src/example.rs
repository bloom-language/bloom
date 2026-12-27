//! Compile a selected kind on demand. Only the loaded catalog supplies grammar
//! rules. Requests supply text and a kind, never compiler input or file paths.
use crate::{catalog::Catalog, guest};
use anyhow::{Context, Result, ensure};
use axum::{Json, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, sync::Arc};
use tree_sitter::{Language, Parser};
use tree_sitter_loader::{CompileConfig, Loader};

#[derive(Deserialize)]
pub struct Request {
    kind: String,
    source: String,
}

#[derive(Serialize)]
pub struct Parse {
    valid: bool,
    nodes: Vec<Node>,
    declarations: Vec<guest::DeclarationInfo>,
    construction_error: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Node {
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

pub async fn parse(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    Json(request): Json<Request>,
) -> Result<Json<Parse>, (StatusCode, String)> {
    if request.source.len() > 32768 {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Examples are limited to 32 KiB".into(),
        ));
    }
    tokio::task::spawn_blocking(move || {
        let kind = catalog
            .kinds
            .get(&request.kind)
            .ok_or((StatusCode::NOT_FOUND, "Unknown declaration kind".into()))?;
        let grammar = kind
            .parser
            .get_or_init(|| Grammar::compile(&catalog, &request.kind).map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e.clone()))?;
        let mut result = grammar
            .run(&request.source)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        if result.valid {
            match guest::construct(runtime, request.kind, request.source, &result.nodes) {
                Ok(items) => result.declarations = items,
                Err(e) => result.construction_error = Some(format!("{e:#}")),
            }
        }
        Ok(Json(result))
    })
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Parser task failed".into(),
        )
    })?
}

pub struct Grammar {
    language: Language,
    labels: BTreeMap<String, String>,
    embedded: BTreeMap<String, String>,
}

impl Grammar {
    fn compile(catalog: &Catalog, root: &str) -> Result<Self> {
        let mut embedded = BTreeMap::new();
        let (grammar, labels) = compose(catalog, root, &mut embedded)?;
        let (name, code) = tree_sitter_generate::generate_parser_for_grammar(
            &grammar.to_string(),
            Some((0, 1, 0)),
        )
        .context("Cannot generate this grammar")?;
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        fs::create_dir(dir.join("tree_sitter"))?;
        fs::write(
            dir.join("tree_sitter/parser.h"),
            tree_sitter_generate::PARSER_HEADER,
        )?;
        fs::write(dir.join("parser.c"), code)?;
        let mut config = CompileConfig::new(dir, None, None);
        config.name = name;
        let language = Loader::with_parser_lib_path(dir.to_owned())
            .load_language_at_path_with_name(config)
            .context("Cannot compile parser with the local C toolchain")?;
        Ok(Self {
            language,
            labels,
            embedded,
        })
    }

    fn run(&self, source: &str) -> Result<Parse> {
        let mut parser = Parser::new();
        parser.set_language(&self.language)?;
        let tree = parser.parse(source, None).context("Parsing stopped")?;
        let mut cursor = tree.walk();
        let mut nodes = Vec::new();
        loop {
            let n = cursor.node();
            let kind = self
                .labels
                .get(n.kind())
                .map(String::as_str)
                .unwrap_or(n.kind());
            nodes.push(Node {
                context: self.embedded.get(n.kind()).cloned(),
                depth: cursor.depth() as usize,
                kind: kind.into(),
                field: cursor.field_name().map(String::from),
                named: n.is_named(),
                start: n.start_byte(),
                end: n.end_byte(),
                error: n.is_error(),
                missing: n.is_missing(),
            });
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return Ok(Parse {
                        valid: !tree.root_node().has_error(),
                        nodes,
                        declarations: vec![],
                        construction_error: None,
                    });
                }
            }
        }
    }
}

// One start rule per example. Give embedded grammars separate namespaces
// so e.g. Rust and Mermaid can both define an identifier.
fn compose(
    catalog: &Catalog,
    root: &str,
    embedded: &mut BTreeMap<String, String>,
) -> Result<(Value, BTreeMap<String, String>)> {
    let mut ids = vec![root.to_owned()];
    let mut labels = BTreeMap::new();
    let mut rules = serde_json::Map::new();
    let mut index = 0;
    while index < ids.len() {
        let id = ids[index].clone();
        let grammar = &catalog.kinds[&id].grammar;
        let local = grammar["rules"].as_object().context("Missing rules")?;
        ensure!(!local.is_empty(), "No rules for {id}");
        let names: BTreeMap<_, _> = local
            .keys()
            .enumerate()
            .map(|(i, k)| (k.clone(), format!("kind{index}_rule{i}")))
            .collect();
        for (i, (key, value)) in local.iter().enumerate() {
            let mut rule = value.clone();
            lower(&mut rule, catalog, &names, &mut ids, embedded, &mut labels)?;
            let name = &names[key];
            labels.insert(
                name.clone(),
                if index != 0 && i == 0 {
                    id.clone()
                } else {
                    key.clone()
                },
            );
            rules.insert(name.clone(), rule);
        }
        index += 1;
    }
    let extras = catalog.kinds[root]
        .grammar
        .get("extras")
        .cloned()
        .unwrap_or_else(|| json!([{"type":"PATTERN","value":"\\s"}]));
    Ok((
        json!({"name":"bloom_example","rules":rules,"extras":extras}),
        labels,
    ))
}

fn lower(
    node: &mut Value,
    catalog: &Catalog,
    names: &BTreeMap<String, String>,
    ids: &mut Vec<String>,
    embedded: &mut BTreeMap<String, String>,
    labels: &mut BTreeMap<String, String>,
) -> Result<()> {
    if node["type"] == "SYMBOL" {
        let name = node["name"].as_str().context("Missing symbol name")?;
        if let Some(ctx) = name
            .strip_prefix("paragraphs[#")
            .and_then(|s| s.strip_suffix(']'))
        {
            let mut choices = vec![
                json!({"type":"SEQ","members":[{"type":"STRING","value":"''"},{"type":"PATTERN","value":"[^']+"},{"type":"STRING","value":"''"}]}),
            ];
            for target in &catalog.contexts[ctx].supported_by {
                let i = ids.iter().position(|k| k == target).unwrap_or_else(|| {
                    ids.push(target.clone());
                    ids.len() - 1
                });
                let alias = format!("embedded_{}", embedded.len());
                embedded.insert(alias.clone(), ctx.to_owned());
                labels.insert(alias.clone(), target.clone());
                choices.push(json!({"type":"ALIAS","named":true,"value":alias,"content":{"type":"SYMBOL","name":format!("kind{i}_rule0")}}));
            }
            *node = json!({"type":"REPEAT","content":{"type":"CHOICE","members":choices}});
        } else {
            node["name"] = json!(
                names
                    .get(name)
                    .with_context(|| format!("Undefined rule {name}"))?
            );
        }
    } else {
        if let Some(children) = node["members"].as_array_mut() {
            for child in children {
                lower(child, catalog, names, ids, embedded, labels)?;
            }
        }
        if let Some(child) = node.get_mut("content") {
            lower(child, catalog, names, ids, embedded, labels)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Kind;

    #[test]
    fn selected_grammar_controls_fields_ranges_and_recovery() -> Result<()> {
        let mut catalog = Catalog::default();
        catalog.add_kind(
            "demo",
            "pair",
            Kind {
                grammar: json!({"rules":{"pair":{"type":"SEQ","members":[
                {"type":"STRING","value":"🌿"},
                {"type":"FIELD","name":"item","content":{"type":"SYMBOL","name":"word"}},
                {"type":"STRING","value":";"}
            ]},"word":{"type":"PATTERN","value":"[a-z]+"}}}),
                ..Default::default()
            },
        )?;
        let grammar = Grammar::compile(&catalog, "demo.pair")?;
        let input = "🌿 abc;";
        let good = grammar.run(input)?;
        assert!(good.valid);
        let word = good
            .nodes
            .iter()
            .find(|n| n.field.as_deref() == Some("item"))
            .unwrap();
        assert_eq!(&input[word.start..word.end], "abc");
        let bad = grammar.run("🌿 abc")?;
        assert!(!bad.valid);
        assert!(
            bad.nodes
                .iter()
                .any(|n| n.missing && n.kind == ";" && n.start == n.end)
        );
        assert!(!grammar.run("🌿 abc; extra")?.valid);
        Ok(())
    }
}

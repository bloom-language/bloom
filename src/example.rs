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
    pub kind: String,
    pub source: String,
}

#[derive(Serialize)]
pub struct Parse {
    pub valid: bool,
    pub nodes: Vec<Node>,
    pub diagnostics: Vec<Diagnostic>,
    parses: Vec<Occurrence>,
    declarations: Vec<guest::DeclarationInfo>,
    pub construction_error: Option<String>,
}

use bloom_tree::{Node, Tree};

pub fn language<'a>(catalog: &'a Catalog, id: &str) -> Result<&'a Grammar, String> {
    let kind = catalog.kinds.get(id).ok_or("Unknown declaration kind")?;
    kind.parser
        .get_or_init(|| Grammar::compile(catalog, id).map_err(|e| format!("{e:#}")))
        .as_ref()
        .map_err(Clone::clone)
}

pub async fn parse(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    Json(request): Json<Request>,
) -> Result<Json<Parse>, (StatusCode, String)> {
    tokio::task::spawn_blocking(move || inspect(catalog, runtime, request).map(Json))
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Parser task failed".into(),
            )
        })?
}

pub fn inspect(
    catalog: Arc<Catalog>,
    runtime: Arc<guest::Runtime>,
    request: Request,
) -> Result<Parse, (StatusCode, String)> {
    if request.source.len() > 32768 {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Examples are limited to 32 KiB".into(),
        ));
    }
    if !catalog.kinds.contains_key(&request.kind) {
        return Err((StatusCode::NOT_FOUND, "Unknown declaration kind".into()));
    }
    let parsed = resolve(&catalog, &request.kind, &request.source)
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, format!("{e:#}")))?;
    let mut result = parsed.display();
    if result.valid {
        match guest::construct(catalog, runtime, parsed) {
            Ok(items) => result.declarations = items,
            Err(e) => result.construction_error = Some(format!("{e:#}")),
        }
    }
    Ok(result)
}

pub struct Grammar {
    language: Language,
    embedded: BTreeMap<String, String>,
}

impl Grammar {
    fn compile(catalog: &Catalog, root: &str) -> Result<Self> {
        Self::from_json(&catalog.kinds[root].grammar)
    }

    pub fn from_json(raw: &Value) -> Result<Self> {
        let mut embedded = BTreeMap::new();
        let mut grammar = raw.clone();
        let rules = grammar["rules"].as_object_mut().context("Missing rules")?;
        ensure!(!rules.is_empty(), "Empty grammar");
        for (i, rule) in rules.values_mut().enumerate() {
            lower(rule, &mut embedded, i == 0);
        }
        // The loader's cross-process compilation lock is keyed by language
        // name alone. Each temporary output needs an independent lock.
        let temp = tempfile::tempdir()?;
        let suffix = temp
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        grammar["name"] = json!(format!("bloom_example_{suffix}"));
        ensure!(
            grammar.get("externals").is_none_or(|v| v == &json!([])),
            "Custom scanners are unsupported"
        );
        if !embedded.is_empty() {
            grammar["externals"] = json!(
                ["first", "next", "standalone"]
                    .map(|id| json!({"type":"SYMBOL","name":format!("_bloom_{id}")}))
            );
        }
        if grammar.get("extras").is_none() {
            grammar["extras"] = json!([{"type":"PATTERN","value":"\\s"}]);
        }
        let (name, code) = tree_sitter_generate::generate_parser_for_grammar(
            &grammar.to_string(),
            Some((0, 1, 0)),
        )
        .context("Cannot generate this grammar")?;

        let dir = temp.path();
        fs::create_dir(dir.join("tree_sitter"))?;
        fs::write(
            dir.join("tree_sitter/parser.h"),
            tree_sitter_generate::PARSER_HEADER,
        )?;
        fs::write(dir.join("parser.c"), code)?;
        if !embedded.is_empty() {
            fs::write(
                dir.join("scanner.c"),
                include_str!("scanner.c").replace(
                    "tree_sitter_bloom_example_",
                    &format!("tree_sitter_{name}_"),
                ),
            )?;
        }
        let mut config = CompileConfig::new(dir, None, None);
        config.name = name;
        let language = Loader::with_parser_lib_path(dir.to_owned())
            .load_language_at_path_with_name(config)
            .context("Cannot compile parser with the local C toolchain")?;
        Ok(Self { language, embedded })
    }

    pub fn run(&self, source: &str) -> Result<Parse> {
        let mut parser = Parser::new();
        parser.set_language(&self.language)?;
        let tree = parser.parse(source, None).context("Parsing stopped")?;
        let mut cursor = tree.walk();
        let mut nodes = Vec::new();
        loop {
            let n = cursor.node();
            let context = self.embedded.get(n.kind()).cloned();
            let kind = if context.is_some() {
                "paragraph"
            } else {
                n.kind()
            };
            nodes.push(Node {
                target: None,
                body: None,
                context,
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
                        valid: !tree.root_node().has_error()
                            && source[tree.root_node().end_byte()..].trim().is_empty()
                            && source[..tree.root_node().start_byte()].trim().is_empty(),
                        nodes,
                        diagnostics: vec![],
                        parses: vec![],
                        declarations: vec![],
                        construction_error: None,
                    });
                }
            }
        }
    }
}

// Each list becomes a sequence of cover tokens. No candidate grammar or
// catalog membership affects this language's generated parser.
fn lower(node: &mut Value, embedded: &mut BTreeMap<String, String>, standalone: bool) {
    if node["type"] == "SYMBOL"
        && let Some(ctx) = node["name"]
            .as_str()
            .and_then(|s| s.strip_prefix("paragraphs[#")?.strip_suffix(']'))
    {
        let name = format!("bloom_paragraph_{}", embedded.len());
        embedded.insert(name.clone(), ctx.into());
        let token = |id: &str| json!({"type":"ALIAS","named":true,"value":name,"content":{"type":"SYMBOL","name":format!("_bloom_{id}")}});
        *node = json!({"type":"CHOICE","members":[{"type":"BLANK"},{"type":"SEQ","members":[token(if standalone {"standalone"}else{"first"}),{"type":"REPEAT","content":token("next")}]}]});
    } else {
        if let Some(children) = node["members"].as_array_mut() {
            for c in children {
                lower(c, embedded, false);
            }
        }
        if let Some(child) = node.get_mut("content") {
            lower(child, embedded, false);
        }
    }
}

#[derive(Serialize, Clone)]
pub struct Diagnostic {
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub candidates: Vec<String>,
}

// API row indices identify parse roots in the flattened editor view.
// Occurrence ranges use the same parent-relative convention as WIT.
#[derive(Serialize)]
struct Occurrence {
    row: usize,
    grammar: String,
    parent_row: Option<usize>,
    start: usize,
    end: usize,
}

// No back edges. Locations are attached when a particular occurrence is viewed.
pub struct Parsed {
    pub kind: String,
    pub tree: Tree,
    pub children: BTreeMap<usize, Arc<Parsed>>,
    diagnostics: Vec<Diagnostic>,
    pub valid: bool,
}

impl Parsed {
    pub fn display(&self) -> Parse {
        let mut out = Parse {
            valid: self.valid,
            nodes: vec![],
            parses: vec![],
            diagnostics: vec![],
            declarations: vec![],
            construction_error: None,
        };
        self.append(&mut out, 0, 0, None, 0);
        out
    }
    fn append(
        &self,
        out: &mut Parse,
        base: usize,
        depth: usize,
        parent_row: Option<usize>,
        start: usize,
    ) {
        let row_id = out.nodes.len();
        out.parses.push(Occurrence {
            row: row_id,
            grammar: self.kind.clone(),
            parent_row,
            start,
            end: start + self.tree.source.len(),
        });
        for d in &self.diagnostics {
            let mut d = d.clone();
            d.start += base;
            d.end += base;
            out.diagnostics.push(d);
        }
        for (i, n) in self.tree.nodes.iter().enumerate() {
            let mut row = n.clone();
            row.start += base;
            row.end += base;
            row.depth += depth;
            if i == 0 && depth > 0 {
                row.kind = self.kind.clone();
            }
            out.nodes.push(row);
            if let Some(child) = self.children.get(&i) {
                let start = n.input_range().start;
                child.append(out, base + start, depth + n.depth + 1, Some(row_id), start);
            }
        }
    }
    pub fn row_count(&self) -> usize {
        self.tree.nodes.len() + self.children.values().map(|p| p.row_count()).sum::<usize>()
    }
}

pub fn resolve(catalog: &Catalog, kind: &str, source: &str) -> Result<Arc<Parsed>> {
    resolve_with(
        catalog,
        kind,
        language(catalog, kind).map_err(anyhow::Error::msg)?,
        source,
    )
}
pub fn resolve_with(
    catalog: &Catalog,
    kind: &str,
    grammar: &Grammar,
    source: &str,
) -> Result<Arc<Parsed>> {
    Resolver {
        catalog,
        remaining: 4096,
    }
    .read(kind, grammar, source, 0)
}

struct Resolver<'a> {
    catalog: &'a Catalog,
    remaining: usize,
}
impl Resolver<'_> {
    fn read(
        &mut self,
        kind: &str,
        grammar: &Grammar,
        source: &str,
        depth: usize,
    ) -> Result<Arc<Parsed>> {
        ensure!(
            depth < 32 && self.remaining > 0,
            "Paragraph recursion or candidate limit exceeded"
        );
        self.remaining -= 1;
        let raw = grammar.run(source)?;
        let mut parsed = Parsed {
            kind: kind.into(),
            tree: Tree {
                source: source.into(),
                nodes: raw.nodes,
            },
            children: BTreeMap::new(),
            diagnostics: vec![],
            valid: raw.valid,
        };
        for (i, n) in parsed.tree.nodes.iter_mut().enumerate() {
            let Some(ctx) = n.context.as_ref() else {
                continue;
            };
            let text = &source[n.start..n.end];
            let allowed = &self
                .catalog
                .contexts
                .get(ctx)
                .context("Unknown paragraph context")?
                .supported_by;
            let (selector, body, rest_len) = if let Some(rest) = text.strip_prefix(":::{bloom}") {
                let (header, block) = rest.split_once('\n').context("Missing directive body")?;
                let end = block.rfind(":::").context("Missing closing fence")?;
                (
                    Some(header.trim()),
                    block[..end].trim(),
                    block.trim_start().len(),
                )
            } else {
                (None, text, text.len())
            };
            if let Some(selected) = selector.filter(|s| !s.is_empty()) {
                let owner = selected.split('.').next().unwrap();
                if !self.catalog.has_flora(owner) {
                    parsed.valid = false;
                    parsed.diagnostics.push(Diagnostic {
                        start: n.start,
                        end: n.end,
                        message: format!("Unknown flora: {owner}"),
                        candidates: vec![],
                    });
                    continue;
                }
            }
            let top = ctx == "core.top-level";
            let intent = !top && selector.is_none() && is_intent(body);
            let mut matches = vec![];
            let mut nested_failures = vec![];
            for id in allowed {
                if selector.is_some_and(|s| {
                    s != id && id.split_once('.').map(|(owner, _)| owner) != Some(s)
                }) {
                    continue;
                }
                let g = language(self.catalog, id).map_err(anyhow::Error::msg)?;
                let candidate = self.read(id, g, body, depth + 1)?;
                if candidate.valid {
                    matches.push(candidate);
                } else if !candidate.diagnostics.is_empty() {
                    nested_failures.push(candidate);
                }
            }
            let start = n.start + (text.len() - rest_len);
            if matches.len() + usize::from(intent) == 1 {
                if let Some(child) = matches.pop() {
                    if selector.is_some() {
                        n.body = Some(start..start + body.len());
                    }
                    n.target = Some(child.kind.clone());
                    parsed.children.insert(i, child);
                } else {
                    n.kind = "intent".into();
                }
            } else {
                parsed.valid = false;
                if matches.is_empty() && nested_failures.len() == 1 {
                    let child = nested_failures.pop().unwrap();
                    if selector.is_some() {
                        n.body = Some(start..start + body.len());
                    }
                    parsed.children.insert(i, child);
                    continue;
                }
                let mut candidates: Vec<_> = matches.iter().map(|m| m.kind.clone()).collect();
                if intent {
                    candidates.push("intent".into());
                }
                let message = if top && selector == Some("") {
                    "Expected a flora or kind selector in a standalone file".into()
                } else if let Some(id) =
                    selector.filter(|s| s.contains('.') && !self.catalog.kinds.contains_key(*s))
                {
                    format!("Unknown declaration kind: {id}")
                } else if top && candidates.is_empty() {
                    "No matching declaration kind".into()
                } else if candidates.is_empty() {
                    format!("No complete reading in #{ctx}")
                } else {
                    format!("Ambiguous paragraph in #{ctx}: {}", candidates.join(", "))
                };
                parsed.diagnostics.push(Diagnostic {
                    start: n.start,
                    end: n.end,
                    message,
                    candidates,
                });
            }
        }
        Ok(Arc::new(parsed))
    }
}
fn is_intent(s: &str) -> bool {
    let count = s.bytes().take_while(|&b| b == 39).count();
    count >= 2 && s.len() >= 2 * count && s[count..].find(&s[..count]) == Some(s.len() - 2 * count)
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

#[cfg(test)]
mod paragraph_tests {
    use super::*;
    use crate::catalog::{ContextInfo, Kind};

    fn fixture() -> Result<Catalog> {
        let mut c = Catalog::default();
        c.add_context("core", "code", ContextInfo::default())?;
        for (flora, name, grammar) in [
            (
                "rust",
                "function",
                include_str!("../flora/rust/src/function.json"),
            ),
            (
                "mermaid",
                "flowchart",
                include_str!("../flora/mermaid/src/flowchart.json"),
            ),
            (
                "demo",
                "chart",
                include_str!("../flora/demo/src/chart.json"),
            ),
        ] {
            let mut k = Kind {
                grammar: serde_json::from_str(grammar)?,
                ..Default::default()
            };
            if flora == "mermaid" {
                k.supports.insert("core.code".into());
            }
            c.add_kind(flora, name, k)?;
        }
        c.link()?;
        Ok(c)
    }

    #[test]
    fn candidate_changes_reuse_parser_and_preserve_boundaries() -> Result<()> {
        let mut c = fixture()?;
        let source = "fn f() {\n  flowchart { start --> finish }\n}";
        let single = resolve(&c, "rust.function", source)?;
        assert!(single.valid);
        let parser = language(&c, "rust.function").unwrap().language.clone();
        let original = single.tree.embedded().next().unwrap();
        c.contexts
            .get_mut("core.code")
            .unwrap()
            .supported_by
            .insert("demo.chart".into());
        let ambiguous = resolve(&c, "rust.function", source)?;
        assert!(!ambiguous.valid);
        assert_eq!(
            ambiguous.diagnostics[0].candidates,
            ["demo.chart", "mermaid.flowchart"]
        );
        assert_eq!(ambiguous.diagnostics[0].start, original.start);
        assert_eq!(ambiguous.diagnostics[0].end, original.end);
        c.contexts
            .get_mut("core.code")
            .unwrap()
            .supported_by
            .clear();
        let none = resolve(&c, "rust.function", source)?;
        assert!(!none.valid);
        assert!(none.diagnostics[0].candidates.is_empty());
        assert_eq!(parser, language(&c, "rust.function").unwrap().language);
        Ok(())
    }

    #[test]
    fn independent_occurrences_preserve_local_offsets() -> Result<()> {
        let c = fixture()?;
        let chart = "flowchart { a[🌿] --> b }";
        let input = format!("fn f() {{\n  {chart}\n\n  {chart}\n}}");
        let p = resolve(&c, "rust.function", &input)?;
        assert!(p.valid);
        let children: Vec<_> = p.children.values().collect();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].tree, children[1].tree);
        assert_eq!(children[0].tree.nodes[0].start, 0);
        let display = p.display();
        let spans = &display.parses;
        assert_eq!(spans[1].start, input.find(chart).unwrap());
        assert_eq!(spans[2].start, input.rfind(chart).unwrap());
        let moved = resolve(&c, "rust.function", &input.replace("fn f", "fn longer"))?;
        assert_eq!(
            moved.children.values().next().unwrap().tree,
            children[0].tree
        );
        assert_eq!(moved.display().parses[1].start, spans[1].start + 5);
        assert!(!resolve(&c, "rust.function", &input.replace("\n\n", "\n"))?.valid);
        Ok(())
    }

    #[test]
    fn cover_balances_nested_literals_fences_and_indentation() -> Result<()> {
        let g = Grammar::from_json(
            &json!({"rules":{"file":{"type":"SYMBOL","name":"paragraphs[#core.code]"}}}),
        )?;
        let source = "foo { // }\n  r##\"}\"##\n\n  :::\n  [0,2)\n  :::\n  '}'\n}\n\nbar:\n\n  deeper\n\nbaz";
        let parsed = g.run(source)?;
        assert!(parsed.valid);
        let spans: Vec<_> = parsed
            .nodes
            .iter()
            .filter(|n| n.context.is_some())
            .map(|n| &source[n.start..n.end])
            .collect();
        assert_eq!(spans.len(), 3);
        assert!(spans[0].ends_with("\n}"));
        assert_eq!(spans[1], "bar:\n\n  deeper");
        assert_eq!(spans[2], "baz");
        for bad in ["foo ([)]", "foo }", "foo {", "foo \"unfinished"] {
            let r = g.run(bad)?;
            assert!(!r.valid, "{bad} {:?}", r.nodes);
        }
        Ok(())
    }
}

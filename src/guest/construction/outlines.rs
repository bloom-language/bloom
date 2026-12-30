//! Providers see local slices. File addresses are assigned during attachment.
use super::*;
use crate::guest::exports::bloom::flora::kinds_and_contexts::FloraOutlineChild;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub type Handle = Arc<Node>;
pub struct Node {
    component: Arc<Mutex<Component>>,
    handle: ResourceAny,
    identity_hash: String,
    content_hash: String,
    provider: String,
    kind: String,
    name: Option<Vec<String>>,
    input: View,
    children: OnceLock<Result<Vec<Handle>, String>>,
}

impl Scope {
    pub(super) fn outline(&self, provider: &str, input: &View) -> Result<Handle> {
        ensure!(
            self.session
                .catalog
                .outline_providers
                .contains_key(provider),
            "Unknown outline provider: {provider}"
        );
        ensure!(self.depth < 16, "Recursive outline provider invocation");
        let (owner, name) = provider
            .split_once('.')
            .context("Unqualified outline provider")?;
        let (mut store, bindings, source) = self.instantiate(owner, input)?;
        let api = bindings.bloom_flora_kinds_and_contexts();
        let flora = api.call_create(&mut store)?;
        let mut selected = None;
        for entry in api.flora().call_outline_providers(&mut store, flora)? {
            if api.outline_provider().call_name(&mut store, entry)? == name {
                selected = Some(entry);
            } else {
                entry.resource_drop(&mut store)?;
            }
        }
        flora.resource_drop(&mut store)?;
        let selected = selected.context("Missing outline provider")?;
        let handle = api
            .outline_provider()
            .call_outline_source(&mut store, selected, Resource::new_borrow(0), source)?
            .map_err(anyhow::Error::msg)?;
        selected.resource_drop(&mut store)?;
        let component = Arc::new(Mutex::new(Component {
            store,
            bindings,
            owner: owner.into(),
        }));
        let root = Node::wrap(component, provider, handle)?;
        ensure!(
            input.relative(&root.input)? == (0..input.read().len()),
            "Provider changed root input"
        );
        Ok(root)
    }
}

impl Node {
    fn wrap(
        component: Arc<Mutex<Component>>,
        provider: &str,
        handle: ResourceAny,
    ) -> Result<Handle> {
        let (kind, name, input) = {
            let mut guard = component.lock().unwrap();
            let Component {
                bindings, store, ..
            } = &mut *guard;
            let api = bindings.bloom_flora_kinds_and_contexts().flora_outline();
            let kind = api.call_kind(&mut *store, handle)?;
            let name = api.call_name(&mut *store, handle)?;
            let view = api.call_input(&mut *store, handle)?;
            (kind, name, store.data_mut().table.delete(view)?)
        };
        ensure!(!kind.is_empty(), "Missing outline kind");
        let content_hash = hash(input.read().as_bytes());
        let identity_hash = hash(&serde_json::to_vec(&(
            provider,
            &kind,
            &name,
            name.is_none().then_some(&content_hash),
        ))?);
        Ok(Arc::new(Node {
            identity_hash,
            content_hash,
            component,
            handle,
            provider: provider.into(),
            kind,
            name,
            input,
            children: OnceLock::new(),
        }))
    }
    fn load_children(&self) -> Result<Vec<Handle>> {
        let entries = {
            let mut guard = self.component.lock().unwrap();
            let Component {
                bindings, store, ..
            } = &mut *guard;
            bindings
                .bloom_flora_kinds_and_contexts()
                .flora_outline()
                .call_children(store, self.handle)?
        };
        let mut result = vec![];
        let mut end = 0;
        for entry in entries {
            let child = match entry {
                FloraOutlineChild::Local(h) => {
                    Self::wrap(self.component.clone(), &self.provider, h)?
                }
                FloraOutlineChild::Wrapped(h) => self
                    .component
                    .lock()
                    .unwrap()
                    .store
                    .data_mut()
                    .table
                    .delete(h)?,
            };
            let span = self.input.relative(&child.input)?;
            ensure!(
                span.start >= end,
                "Unordered or overlapping outline children"
            );
            end = span.end;
            result.push(child);
        }
        Ok(result)
    }
    fn children(&self) -> Result<&[Handle], String> {
        self.children
            .get_or_init(|| self.load_children().map_err(|e| format!("{e:#}")))
            .as_deref()
            .map_err(Clone::clone)
    }
}

impl HostOutline for State {
    fn identity_hash(&mut self, h: Resource<Handle>) -> Result<String> {
        Ok(self.table.get(&h)?.identity_hash.clone())
    }
    fn content_hash(&mut self, h: Resource<Handle>) -> Result<String> {
        Ok(self.table.get(&h)?.content_hash.clone())
    }
    fn kind(&mut self, h: Resource<Handle>) -> Result<String> {
        Ok(self.table.get(&h)?.kind.clone())
    }
    fn name(&mut self, h: Resource<Handle>) -> Result<Option<Vec<String>>> {
        Ok(self.table.get(&h)?.name.clone())
    }
    fn input(&mut self, h: Resource<Handle>) -> Result<Resource<View>> {
        Ok(self.table.push(self.table.get(&h)?.input.clone())?)
    }
    fn clone(&mut self, h: Resource<Handle>) -> Result<Resource<Handle>> {
        Ok(self.table.push(self.table.get(&h)?.clone())?)
    }
    fn children(&mut self, h: Resource<Handle>) -> Result<Result<Vec<Resource<Handle>>, String>> {
        let node = self.table.get(&h)?.clone();
        let list = match node.children() {
            Ok(children) => children,
            Err(e) => return Ok(Err(e)),
        };
        Ok(Ok(list
            .iter()
            .map(|child| self.table.push(child.clone()))
            .collect::<Result<_, _>>()?))
    }
    fn drop(&mut self, h: Resource<Handle>) -> Result<()> {
        self.table.delete(h)?;
        Ok(())
    }
}

#[derive(Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Label {
    Named(Vec<String>),
    Hash(String),
}
#[derive(Clone, Serialize)]
struct Step {
    kind: String,
    label: Label,
    ordinal: Option<u32>,
}

#[derive(Serialize)]
struct Item {
    provider: String,
    kind: String,
    name: Option<Vec<String>>,
    selector: Vec<Step>,
    parent: Option<usize>,
    start: usize,
    end: usize,
    line: usize,
    content_hash: String,
    identity_hash: String,
}
#[derive(Default, Serialize)]
struct File {
    items: Vec<Item>,
    error: Option<String>,
}
#[derive(Default, Serialize)]
pub struct Index(BTreeMap<String, File>);

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl File {
    fn visit(
        &mut self,
        node: &Node,
        parent: Option<usize>,
        selector: Vec<Step>,
        lines: &[usize],
    ) -> Result<()> {
        let index = self.items.len();
        let start = node.input.range.start;
        self.items.push(Item {
            provider: node.provider.clone(),
            kind: node.kind.clone(),
            name: node.name.clone(),
            parent,
            selector: selector.clone(),
            start,
            end: node.input.range.end,
            line: 1 + lines.partition_point(|i| *i < start),
            content_hash: node.content_hash.clone(),
            identity_hash: node.identity_hash.clone(),
        });
        let children = node.children().map_err(anyhow::Error::msg)?;
        let mut counts = BTreeMap::new();
        let mut keys = vec![];
        for child in children {
            let label = child
                .name
                .clone()
                .map(Label::Named)
                .unwrap_or_else(|| Label::Hash(child.identity_hash.clone()));
            let key = (child.kind.clone(), label);
            *counts.entry(key.clone()).or_insert(0) += 1;
            keys.push(key);
        }
        let mut seen = BTreeMap::new();
        for (child, key) in children.iter().zip(keys) {
            let mut path = selector.clone();
            let n = seen.entry(key.clone()).or_insert(0);
            *n += 1;
            let ordinal = (counts[&key] > 1).then_some(*n);
            path.push(Step {
                kind: key.0,
                label: key.1,
                ordinal,
            });
            self.visit(child, Some(index), path, lines)?;
        }
        Ok(())
    }
}

impl Index {
    pub fn add(
        &mut self,
        catalog: Arc<Catalog>,
        runtime: Arc<Runtime>,
        path: &str,
        provider: &str,
        text: &str,
    ) {
        let session = Arc::new(Session {
            catalog,
            runtime,
            next_source: AtomicU32::new(1),
            next_declaration: AtomicU32::new(1),
        });
        let scope = Scope {
            session,
            context: None,
            depth: 0,
        };
        let mut file = File::default();
        let lines: Vec<_> = text.match_indices('\n').map(|(i, _)| i).collect();
        if let Err(e) = scope
            .outline(provider, &View::new(text))
            .and_then(|root| file.visit(&root, None, vec![], &lines))
        {
            file.items.clear();
            file.error = Some(format!("{e:#}"));
        }
        self.0.insert(path.into(), file);
    }

    pub(super) fn reference(&self, id: OutlineId) -> Value {
        let selector: Vec<_> = id
            .selector
            .into_iter()
            .map(|step| Step {
                kind: step.kind,
                ordinal: step.ordinal,
                label: match step.label {
                    OutlineLabel::Named(n) => Label::Named(n),
                    OutlineLabel::Hash(h) => Label::Hash(h),
                },
            })
            .collect();
        let mut value = json!({"$outline":{"path":id.path,"selector":selector}});
        match self.resolve(&id.path, &selector) {
            Ok(target) => value["target"] = json!(target),
            Err(error) => value["error"] = json!(error.to_string()),
        }
        value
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

    fn resolve(&self, path: &str, selector: &[Step]) -> Result<usize> {
        let file = self
            .0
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

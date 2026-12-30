//! Providers see local slices. File addresses are assigned during attachment.
use super::*;
use crate::guest::exports::bloom::flora::kinds_and_contexts::FloraOutlineChild;
pub use bloom_cli_sdk::outlines::Index;
use bloom_cli_sdk::outlines::{self as api, File, Item, Label, Step};
use sha2::{Digest, Sha256};

pub type Handle = Arc<Node>;
pub struct Node {
    name_span: Option<Span>,
    attachments: Vec<Attachment>,
    diagnostics: Vec<Diagnostic>,
    fingerprints: Option<OutlineFingerprints>,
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
        let (kind, name, input, name_span, attachments, diagnostics, fingerprints) = {
            let mut guard = component.lock().unwrap();
            let Component {
                bindings, store, ..
            } = &mut *guard;
            let api = bindings.bloom_flora_kinds_and_contexts().flora_outline();
            let kind = api.call_kind(&mut *store, handle)?;
            let name = api.call_name(&mut *store, handle)?;
            let view = api.call_input(&mut *store, handle)?;
            (
                kind,
                name,
                store.data_mut().table.delete(view)?,
                api.call_name_span(&mut *store, handle)?,
                api.call_attachments(&mut *store, handle)?,
                api.call_diagnostics(&mut *store, handle)?,
                api.call_fingerprints(&mut *store, handle)?,
            )
        };
        ensure!(!kind.is_empty(), "Missing outline kind");
        for span in name_span
            .iter()
            .chain(attachments.iter().map(|a| &a.range))
            .chain(diagnostics.iter().map(|d| &d.range))
        {
            input.slice(span.start as usize..span.end as usize)?;
        }
        let content_hash = hash(input.read().as_bytes());
        let identity_hash = hash(&serde_json::to_vec(&(
            provider,
            &kind,
            &name,
            name.is_none().then(|| {
                fingerprints
                    .as_ref()
                    .map(|f| (f.scheme.as_str(), &f.own))
                    .unwrap_or(("exact", &content_hash))
            }),
        ))?);
        Ok(Arc::new(Node {
            name_span,
            attachments,
            diagnostics,
            fingerprints,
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
    fn name_span(&mut self, h: Resource<Handle>) -> Result<Option<Span>> {
        Ok(self.table.get(&h)?.name_span)
    }
    fn diagnostics(&mut self, h: Resource<Handle>) -> Result<Vec<Diagnostic>> {
        Ok(self.table.get(&h)?.diagnostics.clone())
    }
    fn attachments(&mut self, h: Resource<Handle>) -> Result<Vec<Attachment>> {
        Ok(self.table.get(&h)?.attachments.clone())
    }
    fn fingerprints(&mut self, h: Resource<Handle>) -> Result<Option<OutlineFingerprints>> {
        Ok(self.table.get(&h)?.fingerprints.clone())
    }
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

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn visit(
    file: &mut File,
    node: &Node,
    parent: Option<usize>,
    selector: Vec<Step>,
    lines: &[usize],
) -> Result<()> {
    let index = file.items.len();
    let start = node.input.range.start;
    let absolute = |s: Span| start + s.start as usize..start + s.end as usize;
    file.items.push(Item {
        name_span: node.name_span.map(absolute),
        attachments: node
            .attachments
            .iter()
            .map(|a| {
                let kind = match a.kind {
                    AttachmentKind::Comment => api::AttachmentKind::Comment,
                    AttachmentKind::Annotation => api::AttachmentKind::Annotation,
                };
                api::Attachment {
                    kind,
                    range: absolute(a.range),
                }
            })
            .collect(),
        diagnostics: node
            .diagnostics
            .iter()
            .map(|d| {
                let level = match d.level {
                    Severity::Error => bloom_cli_sdk::Severity::Error,
                    Severity::Warning => bloom_cli_sdk::Severity::Warning,
                    Severity::Info => bloom_cli_sdk::Severity::Info,
                };
                api::Diagnostic {
                    level,
                    message: d.message.clone(),
                    range: absolute(d.range),
                }
            })
            .collect(),
        fingerprints: node.fingerprints.as_ref().map(|f| api::Fingerprints {
            scheme: f.scheme.clone(),
            own: f.own.clone(),
            structural: f.structural.clone(),
        }),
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
        visit(file, child, Some(index), path, lines)?;
    }
    Ok(())
}
pub fn add(
    index: &mut Index,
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
        .and_then(|root| visit(&mut file, &root, None, vec![], &lines))
    {
        file.items.clear();
        file.error = Some(format!("{e:#}"));
    }
    index.files.insert(path.into(), file);
}

pub(super) fn reference(index: &Index, id: OutlineId) -> api::Reference {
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
    let resolution = match index.resolve(&id.path, &selector) {
        Ok(target) => api::Resolution::Resolved { target },
        Err(e) => api::Resolution::Unresolved {
            error: e.to_string(),
        },
    };
    api::Reference {
        address: api::Address {
            path: id.path,
            selector,
        },
        resolution,
    }
}

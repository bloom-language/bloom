use super::{Discovery, Runtime, State, bloom::flora::construction::*};
use crate::{catalog::Catalog, example};
use anyhow::{Context, Result, ensure};
use bloom_tree::{Node, Tree};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering as MemoryOrder};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use wasmtime::{
    Store,
    component::{Resource, ResourceAny, ResourceTable},
};
use wasmtime_wasi::WasiCtx;

#[derive(Serialize)]
pub struct DeclarationInfo {
    identity: u32,
    kind: String,
    name: Option<String>,
    parent: Option<u32>,
    context: Option<String>,
    contents: String,
    node: Option<usize>,
    generated: Option<Generated>,
    component: Option<String>,
    options: Vec<(String, String)>,
    buds: Vec<u32>,
}

// Separate roots are constructed in isolated stores. Give the CLI snapshot
// dense identities across the complete project, preserving guest bud order.
pub fn renumber(items: &mut [DeclarationInfo], offset: usize) -> Result<()> {
    let ids: BTreeMap<_, _> = items
        .iter()
        .enumerate()
        .map(|(i, d)| (d.identity, (offset + i + 1) as u32))
        .collect();
    ensure!(ids.len() == items.len(), "Repeated declaration identity");
    let map = |id: u32| {
        ids.get(&id)
            .copied()
            .context("Unknown declaration identity")
    };
    for item in items {
        item.identity = map(item.identity)?;
        item.parent = item.parent.map(map).transpose()?;
        for bud in &mut item.buds {
            *bud = map(*bud)?;
        }
    }
    Ok(())
}

// Each request owns a directory. Only metadata crosses stores, never a guest resource.
struct Session {
    runtime: Arc<Runtime>,
    directory: Mutex<Vec<(Option<u32>, Option<String>)>>,
    catalog: Arc<Catalog>,
    next_source: AtomicU32,
}

pub(super) struct Frame {
    session: Arc<Session>,
    parent: Option<u32>,
    identity: Option<u32>,
    input: Input,

    children: BTreeMap<u32, Live>,
    depth: usize,
}

// A live declaration owns its component store and, transitively, its children.
// Dropping the root releases the entire request, including any guest-retained handles.
struct Live {
    store: Store<State>,
    bindings: Discovery,
    handle: ResourceAny,
    identity: u32,
    kind: String,
}

struct Input {
    tree: View,
    component: Option<String>,
    context: Option<ContextId>,
    options: Vec<LinkOption>,
}

pub fn construct(
    catalog: Arc<Catalog>,
    runtime: Arc<Runtime>,
    parsed: Arc<example::Parsed>,
) -> Result<Vec<DeclarationInfo>> {
    construct_at(catalog, runtime, parsed, None)
}

pub fn construct_at(
    catalog: Arc<Catalog>,
    runtime: Arc<Runtime>,
    parsed: Arc<example::Parsed>,
    file: Option<(&str, usize)>,
) -> Result<Vec<DeclarationInfo>> {
    let kind = parsed.kind.clone();
    let mut tree = View::root(&catalog, parsed, 0)?;
    if let Some((path, start)) = file {
        tree.origin = Some((path.into(), start.try_into()?));
    }
    let session = Arc::new(Session {
        runtime,
        directory: Mutex::default(),
        catalog,
        next_source: AtomicU32::new(1),
    });
    let input = Input {
        tree,
        component: None,
        context: None,
        options: vec![],
    };
    let mut root = Live::new(session, kind, input, None, 0)?;
    let mut result = Vec::new();
    root.visit(&mut result)?;
    Ok(result)
}

impl Frame {
    fn validate(&self, kind: &str, input: &Input) -> Result<()> {
        let tree = &input.tree;
        let context = input
            .context
            .as_ref()
            .map(|c| format!("{}.{}", c.flora, c.name));
        ensure!(tree.parsed.kind == kind, "Tree belongs to another kind");
        if let Some((parent, at)) = &tree.parent {
            ensure!(
                parent.parsed.tree.nodes[*at].context == context,
                "Wrong embedded context"
            );
        }
        let catalog = &self.session.catalog;
        if let Some(id) = context {
            let ctx = catalog.contexts.get(&id).context("Unknown context")?;
            ensure!(ctx.supported_by.contains(kind), "Unsupported context");
            for opt in &input.options {
                ensure!(
                    ctx.options.iter().any(|o| o.name == opt.key.text),
                    "Unknown option {}",
                    opt.key.text
                );
            }
            for opt in &ctx.options {
                let count = input
                    .options
                    .iter()
                    .filter(|o| o.key.text == opt.name)
                    .count();
                ensure!(
                    count <= 1 && (!opt.required || count == 1),
                    "Missing or repeated option {}",
                    opt.name
                );
            }
        } else {
            ensure!(input.options.is_empty(), "Options require a context");
        }
        Ok(())
    }
}

impl Live {
    fn new(
        session: Arc<Session>,
        kind: String,
        input: Input,
        parent: Option<u32>,
        depth: usize,
    ) -> Result<Self> {
        ensure!(depth < 16, "Example nesting exceeds 16 declarations");
        let (owner, local) = kind.split_once('.').context("Unqualified kind")?;
        let runtime = &session.runtime;
        let component = runtime.components.get(owner).context("Unknown flora")?;
        let mut table = ResourceTable::new();
        let tree = table.push(input.tree.clone())?;
        let context = input.context.clone();
        let options = input.options.clone();
        // Use a fresh instance even for A → B → A. Wasm cannot synchronously
        // re-enter the still-active instance of A through its own imports.
        let mut store = Store::new(
            runtime.linker.engine(),
            State {
                ctx: WasiCtx::builder().build(),
                table,
                construction: Some(Frame {
                    session: session.clone(),
                    parent,
                    identity: None,
                    input,

                    children: BTreeMap::new(),
                    depth,
                }),
            },
        );
        let bindings = Discovery::instantiate(&mut store, component, &runtime.linker)?;
        let api = bindings.bloom_flora_kinds_and_contexts();
        let flora = api.call_create(&mut store)?;
        let mut selected = None;
        for candidate in api.flora().call_kinds(&mut store, flora)? {
            if api.kind().call_name(&mut store, candidate)? == local {
                selected = Some(candidate);
            } else {
                candidate.resource_drop(&mut store)?;
            }
        }
        flora.resource_drop(&mut store)?;
        let selected = selected.context("Kind missing at construction")?;
        let handle = api
            .kind()
            .call_instantiate(
                &mut store,
                selected,
                Resource::new_borrow(0),
                Resource::new_borrow(0),
                parent.map(Resource::new_own),
                context.as_ref(),
                &options,
                tree,
            )?
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("Constructing {kind}"))?;
        selected.resource_drop(&mut store)?;
        let identity = api
            .flora_declaration()
            .call_identity(&mut store, handle)?
            .rep();
        ensure!(
            store.data().construction.as_ref().and_then(|f| f.identity) == Some(identity),
            "Unregistered declaration identity"
        );
        Ok(Self {
            store,
            bindings,
            handle,
            identity,
            kind,
        })
    }
    fn contents(&mut self) -> Result<String> {
        self.bindings
            .bloom_flora_kinds_and_contexts()
            .flora_declaration()
            .call_contents(&mut self.store, self.handle)?
            .map_err(anyhow::Error::msg)
    }
    fn visit(&mut self, output: &mut Vec<DeclarationInfo>) -> Result<()> {
        let contents = self.contents()?;
        let api = self
            .bindings
            .bloom_flora_kinds_and_contexts()
            .flora_declaration();
        let name = api.call_name(&mut self.store, self.handle)?;
        let buds: Vec<_> = api
            .call_buds(&mut self.store, self.handle, Resource::new_borrow(0))?
            .map_err(anyhow::Error::msg)?
            .into_iter()
            .map(|h| h.rep())
            .collect();
        let frame = self
            .store
            .data_mut()
            .construction
            .as_mut()
            .context("Missing construction frame")?;
        let input = &frame.input;
        let context = input
            .context
            .as_ref()
            .map(|c| format!("{}.{}", c.flora, c.name));
        let authored = input.tree.source_id == 0;
        let entry = frame.session.directory.lock().unwrap()[self.identity as usize - 1].clone();
        ensure!(entry.1 == name, "Declaration name disagrees with directory");
        output.push(DeclarationInfo {
            identity: self.identity,
            kind: self.kind.clone(),
            name,
            parent: frame.parent,
            context,
            contents,
            node: authored.then_some(input.tree.row),
            generated: (!authored).then(|| Generated {
                source_id: input.tree.source_id,
                tree: input.tree.parsed.tree.clone(),
            }),
            component: input.component.clone(),
            options: input
                .options
                .iter()
                .map(|o| (o.key.text.clone(), o.value.text.clone()))
                .collect(),
            buds: buds.clone(),
        });
        for id in buds {
            frame
                .children
                .remove(&id)
                .context("Unknown or repeated bud")?
                .visit(output)?;
        }
        Ok(())
    }
}

impl Host for State {}
impl HostFreshId for State {
    fn ord(&mut self, id: Resource<FreshId>, other: Resource<FreshId>) -> Ordering {
        match id.rep().cmp(&other.rep()) {
            std::cmp::Ordering::Less => Ordering::LessThan,
            std::cmp::Ordering::Equal => Ordering::EqualTo,
            std::cmp::Ordering::Greater => Ordering::GreaterThan,
        }
    }
    fn hash(&mut self, id: Resource<FreshId>) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        id.rep().hash(&mut hasher);
        hasher.finish()
    }
    fn clone(&mut self, id: Resource<FreshId>) -> Resource<FreshId> {
        Resource::new_own(id.rep())
    }
    fn drop(&mut self, _: Resource<FreshId>) -> Result<()> {
        Ok(())
    }
}
impl HostDirectory for State {
    fn fresh(
        &mut self,
        _: Resource<Directory>,
        name: Option<String>,
    ) -> Result<Resource<FreshId>, String> {
        let frame = self.construction.as_mut().ok_or("Outside construction")?;
        if frame.identity.is_some() {
            return Err("Already registered".into());
        }
        let mut entries = frame.session.directory.lock().unwrap();
        if entries.len() >= 64 {
            return Err("Example exceeds 64 declarations".into());
        }
        entries.push((frame.parent, name));
        frame.identity = Some(entries.len() as u32);
        Ok(Resource::new_own(entries.len() as u32))
    }
    fn lookup(&mut self, _: Resource<Directory>, id: Resource<FreshId>) -> Option<Entry> {
        self.construction
            .as_ref()?
            .session
            .directory
            .lock()
            .ok()?
            .get(id.rep().checked_sub(1)? as usize)
            .map(|(parent, name)| Entry {
                parent: parent.map(Resource::new_own),
                name: name.clone(),
            })
    }
    fn drop(&mut self, _: Resource<Directory>) -> Result<()> {
        Ok(())
    }
}
fn qualified(target: VocabularyKind) -> Result<String, String> {
    if target.flora.contains('.')
        || target
            .kind
            .iter()
            .any(|part| part.is_empty() || part.contains('.'))
    {
        return Err("Invalid kind path".into());
    }
    Ok(format!("{}.{}", target.flora, target.kind.join(".")))
}

impl HostBloomContext for State {
    fn create_grammar_from_json(
        &mut self,
        _: Resource<BloomContext>,
        json: String,
    ) -> Result<Resource<Grammar>, String> {
        let value: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        if value["rules"]
            .as_object()
            .is_none_or(|rules| rules.is_empty())
            || value
                .get("externals")
                .is_some_and(|v| v != &serde_json::json!([]))
        {
            return Err("Expected nonempty grammar rules without external scanners".into());
        }
        self.table
            .push(Syntax { json, kind: None })
            .map_err(|e| e.to_string())
    }
    fn grammar_for(
        &mut self,
        _: Resource<BloomContext>,
        target: VocabularyKind,
    ) -> Result<Resource<Grammar>, String> {
        let frame = self
            .construction
            .as_ref()
            .ok_or("Vocabulary is still loading")?;
        let syntax = Syntax::registered(&frame.session.catalog, &qualified(target)?)
            .map_err(|e| e.to_string())?;
        self.table.push(syntax).map_err(|e| e.to_string())
    }
    fn parse(
        &mut self,
        _: Resource<BloomContext>,
        grammar: Resource<Grammar>,
        source: String,
    ) -> Result<Resource<ParseTree>, String> {
        let frame = self
            .construction
            .as_ref()
            .ok_or("Vocabulary is still loading")?;
        if source.len() > 32768 {
            return Err("Generated source exceeds 32 KiB".into());
        }
        let syntax = self.table.get(&grammar).map_err(|e| e.to_string())?.clone();
        let source_id = frame.session.next_source.fetch_add(1, MemoryOrder::Relaxed);
        if source_id > 64 {
            return Err("Example exceeds 64 generated parses".into());
        }
        let catalog = &frame.session.catalog;
        let parsed = if let Some(kind) = &syntax.kind {
            example::resolve(catalog, kind, &source)
        } else {
            let value = serde_json::from_str(&syntax.json).map_err(|e| e.to_string())?;
            example::Grammar::from_json(&value)
                .and_then(|g| example::resolve_with(catalog, "<private>", &g, &source))
        }
        .map_err(|e| format!("{e:#}"))?;
        if !parsed.valid {
            return Err(format!("Syntax error in generated {}", parsed.kind));
        }
        self.table
            .push(View {
                parsed,
                syntax,
                source_id,
                origin: None,
                parent: None,
                row: 0,
            })
            .map_err(|e| e.to_string())
    }
    fn instantiate_child(
        &mut self,
        _: Resource<BloomContext>,
        target: VocabularyKind,
        input: Resource<ParseTree>,
        parent: Resource<FreshId>,
        component: Option<String>,
        context: Option<ContextId>,
        options: Vec<LinkOption>,
    ) -> Result<Resource<Declaration>, String> {
        let frame = self.construction.as_mut().ok_or("Outside construction")?;
        if frame.identity != Some(parent.rep()) {
            return Err("Wrong parent".into());
        }
        let kind = qualified(target)?;
        let tree = self.table.get(&input).map_err(|e| e.to_string())?.clone();
        let input = Input {
            tree,
            component,
            context,
            options,
        };
        frame.validate(&kind, &input).map_err(|e| e.to_string())?;
        let child = Live::new(
            frame.session.clone(),
            kind,
            input,
            Some(parent.rep()),
            frame.depth + 1,
        )
        .map_err(|e| format!("{e:#}"))?;
        let id = child.identity;
        frame.children.insert(id, child);
        Ok(Resource::new_own(id))
    }
    fn drop(&mut self, _: Resource<BloomContext>) -> Result<()> {
        Ok(())
    }
}
impl HostDeclaration for State {
    fn identity(&mut self, handle: Resource<Declaration>) -> Resource<FreshId> {
        Resource::new_own(handle.rep())
    }
    fn contents(&mut self, handle: Resource<Declaration>) -> Result<String, String> {
        self.construction
            .as_mut()
            .and_then(|f| f.children.get_mut(&handle.rep()))
            .ok_or("Unknown child")?
            .contents()
            .map_err(|e| format!("{e:#}"))
    }
    fn clone(&mut self, handle: Resource<Declaration>) -> Resource<Declaration> {
        Resource::new_own(handle.rep())
    }
    fn drop(&mut self, _: Resource<Declaration>) -> Result<()> {
        Ok(())
    }
}

#[derive(Serialize)]
struct Generated {
    source_id: u32,
    #[serde(flatten)]
    tree: Tree,
}

#[derive(Clone)]
pub struct Syntax {
    pub(super) json: String,
    kind: Option<String>,
}
impl Syntax {
    fn registered(catalog: &Catalog, id: &str) -> Result<Self> {
        let kind = catalog.kinds.get(id).context("Unknown kind")?;
        Ok(Self {
            json: kind.grammar.to_string(),
            kind: Some(id.into()),
        })
    }
}
pub struct Location(String);

// A view points up through occurrences. Parsed data only points down, so
// retaining a child's origin never introduces an Arc cycle.
#[derive(Clone)]
pub struct View {
    parsed: Arc<example::Parsed>,
    syntax: Syntax,
    source_id: u32,
    origin: Option<(String, u32)>,
    parent: Option<(Arc<View>, usize)>,
    row: usize,
}
impl View {
    fn root(catalog: &Catalog, parsed: Arc<example::Parsed>, source_id: u32) -> Result<Self> {
        Ok(Self {
            syntax: Syntax::registered(catalog, &parsed.kind)?,
            parsed,
            source_id,
            origin: None,
            parent: None,
            row: 0,
        })
    }
    fn embedded(&self, at: usize, catalog: &Catalog) -> Result<Self> {
        let child = self
            .parsed
            .children
            .get(&at)
            .context("Expected an independently parsed declaration")?;
        let before: usize = self
            .parsed
            .children
            .range(..at)
            .map(|(_, c)| c.row_count())
            .sum();
        let mut view = Self::root(catalog, child.clone(), self.source_id)?;
        view.row = self.row + at + 1 + before;
        view.parent = Some((Arc::new(self.clone()), at));
        Ok(view)
    }
}
impl HostGrammar for State {
    fn json(&mut self, g: Resource<Grammar>) -> String {
        self.table.get(&g).unwrap().json.clone()
    }
    fn drop(&mut self, g: Resource<Grammar>) -> Result<()> {
        self.table.delete(g)?;
        Ok(())
    }
}
impl HostAbsoluteParseLocation for State {
    fn label(&mut self, l: Resource<AbsoluteParseLocation>) -> String {
        self.table.get(&l).unwrap().0.clone()
    }
    fn drop(&mut self, l: Resource<AbsoluteParseLocation>) -> Result<()> {
        self.table.delete(l)?;
        Ok(())
    }
}
impl HostParseTree for State {
    fn json(&mut self, t: Resource<ParseTree>) -> String {
        serde_json::to_string(&self.table.get(&t).unwrap().parsed.tree).unwrap()
    }
    fn grammar(&mut self, t: Resource<ParseTree>) -> Resource<Grammar> {
        let syntax = self.table.get(&t).unwrap().syntax.clone();
        self.table.push(syntax).unwrap()
    }
    fn clone(&mut self, t: Resource<ParseTree>) -> Resource<ParseTree> {
        let view = self.table.get(&t).unwrap().clone();
        self.table.push(view).unwrap()
    }
    fn span(&mut self, t: Resource<ParseTree>) -> ParseSpan {
        let view = self.table.get(&t).unwrap();
        if let Some((parent, at)) = &view.parent {
            let node = &parent.parsed.tree.nodes[*at];
            let range = node.input_range();
            let (start, end) = (range.start as u32, range.end as u32);
            let parent = (**parent).clone();
            ParseSpan {
                origin: ParseOrigin::Parent(self.table.push(parent).unwrap()),
                start,
                end,
            }
        } else {
            let (label, start) = view.origin.clone().unwrap_or_else(|| {
                (
                    match view.source_id {
                        0 => "editor".into(),
                        n => format!("generated:{n}"),
                    },
                    0,
                )
            });
            let end = start + view.parsed.tree.source.len() as u32;
            let location = Location(label);
            ParseSpan {
                origin: ParseOrigin::Absolute(self.table.push(location).unwrap()),
                start,
                end,
            }
        }
    }
    fn subtree_from_path(
        &mut self,
        t: Resource<ParseTree>,
        path: Vec<u32>,
    ) -> Result<Resource<ParseTree>, String> {
        let view = self.table.get(&t).map_err(|e| e.to_string())?;
        let at = view
            .parsed
            .tree
            .at_path(&path)
            .ok_or("Invalid child path")?;
        self.extract(t, at)
    }
    fn subtree_from_json(
        &mut self,
        t: Resource<ParseTree>,
        json: String,
    ) -> Result<Resource<ParseTree>, String> {
        let node: Node = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let view = self.table.get(&t).map_err(|e| e.to_string())?;
        let mut indices = view
            .parsed
            .tree
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| **n == node);
        let (at, _) = indices.next().ok_or("Modified or unknown embedding")?;
        if indices.next().is_some() {
            return Err("Ambiguous embedding".into());
        }
        self.extract(t, at)
    }
    fn drop(&mut self, t: Resource<ParseTree>) -> Result<()> {
        self.table.delete(t)?;
        Ok(())
    }
}
impl State {
    fn extract(
        &mut self,
        t: Resource<ParseTree>,
        at: usize,
    ) -> Result<Resource<ParseTree>, String> {
        let view = self.table.get(&t).map_err(|e| e.to_string())?;
        let catalog = &self
            .construction
            .as_ref()
            .ok_or("No parse context")?
            .session
            .catalog;
        let child = view.embedded(at, catalog).map_err(|e| e.to_string())?;
        self.table.push(child).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eager_and_lazy_buds_preserve_identity() -> Result<()> {
        let paths = crate::components::build(&["core", "rust", "mermaid", "demo"])?;
        let (catalog, runtime) = crate::guest::discover(paths)?;
        let session = Arc::new(Session {
            catalog: Arc::new(catalog),
            runtime,
            directory: Mutex::default(),
            next_source: AtomicU32::new(1),
        });
        for (kind, source, eager) in [
            ("rust.function", "fn f() {\n  flowchart { a --> b }\n}", 1),
            ("demo.functions", "functions f, g", 0),
        ] {
            let parsed = example::resolve(&session.catalog, kind, source)?;
            let tree = View::root(&session.catalog, parsed, 0)?;
            let mut live = Live::new(
                session.clone(),
                kind.into(),
                Input {
                    tree,
                    component: None,
                    context: None,
                    options: vec![],
                },
                None,
                0,
            )?;
            assert_eq!(
                live.store
                    .data()
                    .construction
                    .as_ref()
                    .unwrap()
                    .children
                    .len(),
                eager
            );
            let api = live
                .bindings
                .bloom_flora_kinds_and_contexts()
                .flora_declaration();
            let mut buds = || -> Result<Vec<u32>> {
                Ok(api
                    .call_buds(&mut live.store, live.handle, Resource::new_borrow(0))?
                    .map_err(anyhow::Error::msg)?
                    .into_iter()
                    .map(|id| id.rep())
                    .collect())
            };
            let first = buds()?;
            assert_eq!(first.len(), if eager == 1 { 1 } else { 2 });
            assert_eq!(first, buds()?);
            assert_eq!(
                live.store
                    .data()
                    .construction
                    .as_ref()
                    .unwrap()
                    .children
                    .len(),
                first.len()
            );
        }
        Ok(())
    }
}

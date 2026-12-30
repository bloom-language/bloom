//! Each candidate runs in an isolated component instance. Only handles to
//! selected children cross back into its store. Losing candidates drop here.
use super::exports::bloom::flora::kinds_and_contexts::{
    FloraDeclarationChild, PropertyValue, SyntaxElement,
};
use super::{Discovery, Runtime, State, bloom::flora::construction::*};
pub mod outlines;
mod properties;
use crate::{example, paragraphs};
use anyhow::{Context, Result, ensure};
use bloom_cli_sdk::Catalog;
use bloom_cli_sdk::{DeclarationId, SourceId};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ops::Range,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU32, Ordering as MemoryOrder},
    },
};
use wasmtime::{
    Store,
    component::{Resource, ResourceAny, ResourceTable},
};
use wasmtime_wasi::WasiCtx;

#[derive(Clone)]
pub struct View {
    text: Arc<str>,
    range: Range<usize>,
    origin: u32,
}
impl View {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            range: 0..text.len(),
            origin: 0,
        }
    }
    fn read(&self) -> &str {
        &self.text[self.range.clone()]
    }
    pub fn slice(&self, r: Range<usize>) -> Result<Self> {
        self.read().get(r.clone()).context("Invalid source span")?;
        Ok(Self {
            text: self.text.clone(),
            range: self.range.start + r.start..self.range.start + r.end,
            origin: self.origin,
        })
    }
    fn relative(&self, child: &View) -> Result<Range<usize>> {
        ensure!(
            Arc::ptr_eq(&self.text, &child.text)
                && self.range.start <= child.range.start
                && child.range.end <= self.range.end,
            "Embedded declaration outside source"
        );
        Ok(child.range.start - self.range.start..child.range.end - self.range.start)
    }
}

struct Session {
    workspace: Option<Arc<outlines::Workspace>>,
    runtime: Arc<Runtime>,
    next_declaration: AtomicU32,
    catalog: Arc<Catalog>,
    next_source: AtomicU32,
}
#[derive(Clone)]
struct Scope {
    session: Arc<Session>,
    depth: usize,
    context: Option<ContextId>,
}
pub(super) struct Frame {
    scope: Scope,
    children: BTreeMap<u32, Live>,
}
// Local implementations share the exporting store. Only independently
// dispatched declarations enter that store's import table, so a local
// wrapper never keeps its own store alive through a reference cycle.
struct Component {
    store: Store<State>,
    bindings: Discovery,
    owner: String,
}
struct Guest {
    component: Arc<Mutex<Component>>,
    handle: ResourceAny,
    buds: OnceLock<Result<Vec<Live>, String>>,
}
#[derive(Clone)]
struct Live {
    id: u32,
    input: View,
    kind: Option<String>,
    context: Option<String>,
    name: Option<String>,
    partial: bool,
    diagnostics: Vec<Diagnostic>,
    guest: Option<Arc<Guest>>,
    alternatives: Vec<Live>,
}

fn qualified(kind: &VocabularyKind) -> String {
    format!("{}.{}", kind.flora, kind.kind.join("."))
}
fn vocabulary(id: &str) -> VocabularyKind {
    let (flora, kind) = id.split_once('.').unwrap();
    VocabularyKind {
        flora: flora.into(),
        kind: kind.split('.').map(String::from).collect(),
    }
}
fn context_name(c: &ContextId) -> String {
    format!("{}.{}", c.flora, c.name)
}
fn range(span: &Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

impl Scope {
    // Private resource keys never cross the component boundary as values.
    fn declaration_key(&self) -> Result<u32> {
        self.session
            .next_declaration
            .try_update(MemoryOrder::Relaxed, MemoryOrder::Relaxed, |id| {
                id.checked_add(1)
            })
            .map_err(|_| anyhow::anyhow!("Declaration handle space exhausted"))
    }
    fn error(
        &self,
        input: View,
        message: impl Into<String>,
        alternatives: Vec<Live>,
    ) -> Result<Live> {
        let end = input.read().len() as u32;
        Ok(Live {
            id: self.declaration_key()?,
            kind: None,
            input,
            name: None,
            partial: true,
            context: self.context.as_ref().map(context_name),
            guest: None,
            alternatives,
            diagnostics: vec![Diagnostic {
                range: Span { start: 0, end },
                level: Severity::Error,
                message: message.into(),
            }],
        })
    }
    fn exact(&self, input: View, target: &str) -> Result<Live> {
        if !self.session.catalog.kinds.contains_key(target) {
            return self.error(input, format!("Unknown kind: {target}"), vec![]);
        }
        match self.attempt(&input, target)? {
            Some(d) => Ok(d),
            None => self.error(input, format!("Expected {target}"), vec![]),
        }
    }
    fn select(&self, whole: View) -> Result<Live> {
        let text = whole.read();
        let mut input = whole.clone();
        let mut selector = None;
        if let Some(rest) = text.strip_prefix(":::{bloom}") {
            let Some((header, block)) = rest.split_once('\n') else {
                return self.error(whole, "Missing directive body", vec![]);
            };
            let Some((body, tail)) = block.rsplit_once(":::") else {
                return self.error(whole, "Missing closing fence", vec![]);
            };
            if !tail.trim().is_empty() && !tail.trim_start().starts_with("//") {
                return self.error(whole, "Invalid closing fence", vec![]);
            }
            let selected = header.trim();
            if selected.is_empty() {
                return self.error(
                    whole,
                    "Expected a flora or kind selector in a standalone file",
                    vec![],
                );
            }
            if let Some(error) = selector_error(&self.session.catalog, selected) {
                return self.error(whole, error, vec![]);
            }
            let start = text.len() - block.len() + body.len() - body.trim_start().len();
            input = whole.slice(start..start + body.trim().len())?;
            selector = Some(selected);
        }
        self.reading(input, selector)
    }

    fn reading(&self, input: View, selector: Option<&str>) -> Result<Live> {
        let catalog = &self.session.catalog;
        let ctx = context_name(self.context.as_ref().context("Missing context")?);
        let Some(allowed) = catalog.contexts.get(&ctx) else {
            return self.error(input, format!("Unknown context #{ctx}"), vec![]);
        };
        let mut complete = vec![];
        let mut partial = vec![];
        for id in &allowed.supported_by {
            if selector.is_some_and(|s| s != id && id.split('.').next() != Some(s)) {
                continue;
            }
            if let Some(candidate) = self.attempt(&input, id)? {
                if candidate.partial {
                    partial.push(candidate)
                } else {
                    complete.push(candidate)
                }
            }
        }
        let recovered = complete.is_empty();
        let mut choices = if recovered { partial } else { complete };
        match choices.len() {
            0 => self.error(
                input,
                if ctx == "core.top-level" {
                    "No matching declaration kind".into()
                } else {
                    format!("No complete reading in #{ctx}")
                },
                vec![],
            ),
            1 => Ok(choices.pop().unwrap()),
            _ => {
                let names = choices
                    .iter()
                    .filter_map(|d| d.kind.as_deref())
                    .collect::<Vec<_>>()
                    .join(", ");
                let reason = if recovered {
                    "Multiple partial readings"
                } else {
                    "Ambiguous paragraph"
                };
                self.error(input, format!("{reason} in #{ctx}: {names}"), choices)
            }
        }
    }
    fn instantiate(
        &self,
        owner: &str,
        input: &View,
    ) -> Result<(Store<State>, Discovery, Resource<View>)> {
        let runtime = &self.session.runtime;
        let component = runtime.components.get(owner).context("Unknown flora")?;
        let mut table = ResourceTable::new();
        let source = table.push(input.clone())?;
        // A -> B -> A cannot re-enter A's active Wasm store.
        let mut store = Store::new(
            runtime.linker.engine(),
            State {
                ctx: WasiCtx::builder().build(),
                table,
                construction: Some(Frame {
                    scope: self.clone(),
                    children: BTreeMap::new(),
                }),
            },
        );
        let bindings = Discovery::instantiate(&mut store, component, &runtime.linker)?;
        Ok((store, bindings, source))
    }
    fn attempt(&self, input: &View, kind: &str) -> Result<Option<Live>> {
        ensure!(self.depth < 16, "Example nesting exceeds 16 declarations");
        let (owner, local) = kind.split_once('.').context("Unqualified kind")?;
        let (mut store, bindings, source) = self.instantiate(owner, input)?;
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
        let Some(handle) = api.kind().call_parse_declaration(
            &mut store,
            selected,
            Resource::new_borrow(0),
            source,
        )?
        else {
            return Ok(None);
        };
        selected.resource_drop(&mut store)?;
        let component = Arc::new(Mutex::new(Component {
            store,
            bindings,
            owner: owner.into(),
        }));
        let live = Guest::wrap(&component, handle, Some((kind, input)))?;
        Ok(Some(live))
    }
}

impl Guest {
    fn wrap(
        component: &Arc<Mutex<Component>>,
        handle: ResourceAny,
        parsed: Option<(&str, &View)>,
    ) -> Result<Live> {
        let mut guard = component.lock().unwrap();
        let Component {
            store,
            bindings,
            owner,
        } = &mut *guard;
        let api = bindings
            .bloom_flora_kinds_and_contexts()
            .flora_declaration();
        let (kind, input, context) = match parsed {
            Some((kind, input)) => (
                kind.to_owned(),
                input.clone(),
                store
                    .data()
                    .frame()?
                    .scope
                    .context
                    .as_ref()
                    .map(context_name),
            ),
            None => {
                let kind = format!("{owner}.{}", api.call_kind(&mut *store, handle)?);
                ensure!(
                    store
                        .data()
                        .frame()?
                        .scope
                        .session
                        .catalog
                        .kinds
                        .contains_key(&kind),
                    "Unknown local kind: {kind}"
                );
                let source = api.call_input(&mut *store, handle)?;
                (kind, store.data_mut().table.delete(source)?, None)
            }
        };
        let name = api.call_name(&mut *store, handle)?;
        let partial = api.call_partial_parse(&mut *store, handle)?;
        let diagnostics = api.call_diagnostics(&mut *store, handle)?;
        for d in &diagnostics {
            input.slice(range(&d.range))?;
        }
        Ok(Live {
            id: store.data().frame()?.scope.declaration_key()?,
            input,
            kind: Some(kind),
            context,
            name,
            partial,
            diagnostics,
            guest: Some(Arc::new(Self {
                component: component.clone(),
                handle,
                buds: OnceLock::new(),
            })),
            alternatives: vec![],
        })
    }

    fn child(&self, child: FloraDeclarationChild) -> Result<Live> {
        match child {
            FloraDeclarationChild::Local(handle) => Self::wrap(&self.component, handle, None),
            FloraDeclarationChild::Wrapped(handle) => Ok(self
                .component
                .lock()
                .unwrap()
                .store
                .data()
                .child(handle.rep())?
                .clone()),
        }
    }

    fn load_buds(&self) -> Result<Vec<Live>> {
        let children = {
            let mut guard = self.component.lock().unwrap();
            let Component {
                bindings, store, ..
            } = &mut *guard;
            bindings
                .bloom_flora_kinds_and_contexts()
                .flora_declaration()
                .call_buds(store, self.handle, Resource::new_borrow(0))?
                .map_err(anyhow::Error::msg)?
        };
        children
            .into_iter()
            .map(|child| self.child(child))
            .collect()
    }
}

impl State {
    fn frame(&self) -> Result<&Frame> {
        self.construction.as_ref().context("Outside declaration")
    }
    fn child(&self, id: u32) -> Result<&Live> {
        self.frame()?
            .children
            .get(&id)
            .context("Unknown declaration")
    }
    fn scope(&self, context: Option<ContextId>) -> Result<Scope> {
        let f = self.frame()?;
        Ok(Scope {
            session: f.scope.session.clone(),
            depth: f.scope.depth + 1,
            context,
        })
    }
    fn retain(&mut self, child: Live) -> Resource<Declaration> {
        let id = child.id;
        self.construction
            .as_mut()
            .unwrap()
            .children
            .insert(id, child);
        Resource::new_own(id)
    }
}
impl Host for State {}
impl HostSource for State {
    fn text(&mut self, s: Resource<View>) -> Result<String> {
        Ok(self.table.get(&s)?.read().into())
    }
    fn clone(&mut self, s: Resource<View>) -> Result<Resource<View>> {
        Ok(self.table.push(self.table.get(&s)?.clone())?)
    }
    fn slice(&mut self, s: Resource<View>, r: Span) -> Result<Result<Resource<View>, String>> {
        match self.table.get(&s)?.slice(range(&r)) {
            Ok(view) => Ok(Ok(self.table.push(view)?)),
            Err(e) => Ok(Err(e.to_string())),
        }
    }
    fn drop(&mut self, s: Resource<View>) -> Result<()> {
        self.table.delete(s)?;
        Ok(())
    }
}
impl HostBloomContext for State {
    fn resolve_outline(
        &mut self,
        _: Resource<BloomContext>,
        id: OutlineId,
    ) -> Result<Result<Resource<outlines::Occurrence>, String>> {
        let Some(workspace) = &self.frame()?.scope.session.workspace else {
            return Ok(Err(
                "Workspace outlines are not available during assembly".into()
            ));
        };
        match workspace.resolve(id) {
            Ok(node) => Ok(Ok(self.table.push(node)?)),
            Err(e) => Ok(Err(e.to_string())),
        }
    }
    fn outline_source(
        &mut self,
        _: Resource<BloomContext>,
        provider: OutlineProviderId,
        input: Resource<View>,
    ) -> Result<Result<Resource<outlines::Handle>, String>> {
        let scope = self.scope(None)?;
        let key = format!("{}.{}", provider.flora, provider.provider);
        match scope.outline(&key, self.table.get(&input)?) {
            Ok(node) => Ok(Ok(self.table.push(node)?)),
            Err(e) => Ok(Err(format!("{e:#}"))),
        }
    }
    fn context(&mut self, _: Resource<BloomContext>) -> Result<Option<ContextId>> {
        Ok(self.frame()?.scope.context.clone())
    }
    fn options(&mut self, _: Resource<BloomContext>) -> Result<Vec<LinkOption>> {
        Ok(vec![])
    }
    fn generated_source(
        &mut self,
        _: Resource<BloomContext>,
        text: String,
    ) -> Result<Resource<View>> {
        let origin = self
            .frame()?
            .scope
            .session
            .next_source
            .try_update(MemoryOrder::Relaxed, MemoryOrder::Relaxed, |id| {
                id.checked_add(1)
            })
            .map_err(|_| anyhow::anyhow!("Source identity space exhausted"))?;
        Ok(self.table.push(View {
            origin,
            ..View::new(&text)
        })?)
    }
    fn parse_declaration(
        &mut self,
        _: Resource<BloomContext>,
        target: VocabularyKind,
        input: Resource<View>,
    ) -> Result<Resource<Declaration>> {
        let child = self
            .scope(None)?
            .exact(self.table.get(&input)?.clone(), &qualified(&target))?;
        Ok(self.retain(child))
    }
    fn parse_declarations(
        &mut self,
        _: Resource<BloomContext>,
        context: ContextId,
        input: Resource<View>,
    ) -> Result<Vec<Resource<Declaration>>> {
        let scope = self.scope(Some(context))?;
        let view = self.table.get(&input)?.clone();
        paragraphs::ranges(view.read())
            .into_iter()
            .map(|r| Ok(self.retain(scope.select(view.slice(r)?)?)))
            .collect()
    }
    fn drop(&mut self, _: Resource<BloomContext>) -> Result<()> {
        Ok(())
    }
}
impl HostDeclaration for State {
    fn buds(
        &mut self,
        d: Resource<Declaration>,
    ) -> Result<Result<Vec<Resource<Declaration>>, String>> {
        let children = self.child(d.rep())?.buds();
        Ok(children.map(|list| list.into_iter().map(|d| self.retain(d)).collect()))
    }
    fn name(&mut self, d: Resource<Declaration>) -> Result<Option<String>> {
        Ok(self.child(d.rep())?.name.clone())
    }
    fn kind(&mut self, d: Resource<Declaration>) -> Result<Option<VocabularyKind>> {
        Ok(self.child(d.rep())?.kind.as_deref().map(vocabulary))
    }
    fn input(&mut self, d: Resource<Declaration>) -> Result<Resource<View>> {
        Ok(self.table.push(self.child(d.rep())?.input.clone())?)
    }
    fn partial_parse(&mut self, d: Resource<Declaration>) -> Result<bool> {
        Ok(self.child(d.rep())?.partial)
    }
    fn diagnostics(&mut self, d: Resource<Declaration>) -> Result<Vec<Diagnostic>> {
        Ok(self.child(d.rep())?.diagnostics.clone())
    }
    fn contents(&mut self, d: Resource<Declaration>) -> Result<Result<String, String>> {
        self.child(d.rep())?.contents()
    }
    fn clone(&mut self, d: Resource<Declaration>) -> Result<Resource<Declaration>> {
        Ok(Resource::new_own(d.rep()))
    }
    fn drop(&mut self, _: Resource<Declaration>) -> Result<()> {
        Ok(())
    }
}

impl Live {
    fn buds(&self) -> Result<Vec<Live>, String> {
        let Some(g) = &self.guest else {
            return Ok(vec![]);
        };
        g.buds
            .get_or_init(|| g.load_buds().map_err(|e| format!("{e:#}")))
            .clone()
    }
    fn contents(&self) -> Result<Result<String, String>> {
        let Some(g) = &self.guest else {
            return Ok(Ok(String::new()));
        };
        let mut guard = g.component.lock().unwrap();
        let Component {
            bindings, store, ..
        } = &mut *guard;
        bindings
            .bloom_flora_kinds_and_contexts()
            .flora_declaration()
            .call_contents(store, g.handle)
    }
}

pub fn selector_error(catalog: &Catalog, selected: &str) -> Option<String> {
    let owner = selected.split('.').next().unwrap();
    if !catalog.has_flora(owner) {
        Some(format!("Unknown flora: {owner}"))
    } else if selected.contains('.') && !catalog.kinds.contains_key(selected) {
        Some(format!("Unknown declaration kind: {selected}"))
    } else {
        None
    }
}

#[derive(Clone, Copy)]
pub enum Target<'a> {
    Exact(&'a str),
    Standalone,
    Paragraph,
    Selected(&'a str),
    Invalid(&'a str),
}

pub fn analyze(
    catalog: Arc<Catalog>,
    runtime: Arc<Runtime>,
    input: View,
    target: Target<'_>,
    offset: u32,
    workspace: &Arc<outlines::Workspace>,
) -> Result<(Range<usize>, example::Parse)> {
    let session = Arc::new(Session {
        workspace: Some(workspace.clone()),
        catalog,
        runtime,
        next_declaration: AtomicU32::new(1),
        next_source: AtomicU32::new(1),
    });
    let scope = Scope {
        session,
        depth: 0,
        context: (!matches!(target, Target::Exact(_))).then(|| ContextId {
            flora: "core".into(),
            name: "top-level".into(),
        }),
    };
    let root = match target {
        Target::Exact(id) => scope.exact(input, id)?,
        Target::Standalone => scope.select(input)?,
        Target::Paragraph => scope.reading(input, None)?,
        Target::Invalid(message) => scope.error(input, message, vec![])?,
        Target::Selected(selector) => {
            // Try balanced prefixes in source order. Retain recovery only
            // when no prefix has a complete interpretation.
            let mut selected = None;
            for r in paragraphs::candidates(input.read()) {
                if r.end == input.read().len() {
                    break;
                }
                let candidate = scope.reading(input.slice(0..r.end)?, Some(selector))?;
                if !candidate.partial || candidate.alternatives.iter().any(|a| !a.partial) {
                    selected = Some(candidate);
                    break;
                }
            }
            match selected {
                Some(candidate) => candidate,
                None => scope.reading(input, Some(selector))?,
            }
        }
    };
    let range = root.input.range.clone();
    let mut snapshot = Snapshot {
        outlines: &workspace.index,
        offset,
        ids: BTreeMap::new(),
        visited: BTreeSet::new(),
        references: VecDeque::new(),
        root: range.start,
        parse: example::Parse {
            valid: true,
            ..Default::default()
        },
    };
    snapshot.visit(root, None, true, true)?;
    // Visit containment first. A reference from an earlier sibling must
    // never claim a later bud's parent or suppress its diagnostics.
    while let Some((child, parent)) = snapshot.references.pop_front() {
        snapshot.visit(child, Some(parent), false, false)?;
    }
    Ok((range, snapshot.parse))
}

// Use snapshot-local labels. No losing candidate can affect displayed IDs.
struct Snapshot<'a> {
    outlines: &'a outlines::Index,
    offset: u32,
    ids: BTreeMap<u32, DeclarationId>,
    visited: BTreeSet<u32>,
    references: VecDeque<(Live, DeclarationId)>,
    root: usize,
    parse: example::Parse,
}

impl Snapshot<'_> {
    fn label(&mut self, id: u32) -> DeclarationId {
        let next = self.offset + self.ids.len() as u32 + 1;
        *self.ids.entry(id).or_insert(DeclarationId(next))
    }
    fn visit(
        &mut self,
        live: Live,
        parent: Option<DeclarationId>,
        logical: bool,
        visible: bool,
    ) -> Result<()> {
        use example::{Diagnostic as Issue, Element, Generated, Record};
        if !self.visited.insert(live.id) {
            return Ok(());
        }
        let identity = self.label(live.id);
        let mut syntax = vec![];
        let mut embedded = vec![];
        let mut referenced = vec![];
        let mut buds = vec![];
        let mut properties = bloom_cli_sdk::Properties::new();
        let contents = live.contents()?.map_err(anyhow::Error::msg)?;
        let mut children = BTreeMap::new();
        if let Some(g) = &live.guest {
            let (fields, elements) = {
                let mut guard = g.component.lock().unwrap();
                let Component {
                    bindings, store, ..
                } = &mut *guard;
                let api = bindings
                    .bloom_flora_kinds_and_contexts()
                    .flora_declaration();
                (
                    api.call_properties(&mut *store, g.handle)?
                        .map_err(anyhow::Error::msg)?,
                    api.call_syntax(store, g.handle)?,
                )
            };
            let mut last = 0;
            for element in elements {
                let (r, item) = match element {
                    SyntaxElement::Token(t) => {
                        let r = range(&t.range);
                        live.input.slice(r.clone())?;
                        let token = Element::Token {
                            start: r.start,
                            end: r.end,
                            capture: t.capture,
                        };
                        (r, token)
                    }
                    SyntaxElement::Embedded(d) => {
                        let wrapped = g.child(d)?;
                        let r = live.input.relative(&wrapped.input)?;
                        let id = wrapped.id;
                        embedded.push(id);
                        children.insert(id, wrapped);
                        let child = Element::Embedded {
                            start: r.start,
                            end: r.end,
                            embedded: self.label(id),
                        };
                        (r, child)
                    }
                };
                ensure!(r.start >= last, "Overlapping or unordered syntax");
                last = r.end;
                syntax.push(item);
            }
            if logical {
                for child in live.buds().map_err(anyhow::Error::msg)? {
                    buds.push(child.id);
                    children.insert(child.id, child);
                }
            }
            properties = g.fields(fields, self.outlines, &mut |child| {
                let id = child.id;
                referenced.push(id);
                children.insert(id, child);
                self.label(id)
            })?;
        }
        let generated = live.input.origin != 0;
        let base = if generated { 0 } else { self.root };
        let start = live.input.range.start - base;
        let end = live.input.range.end - base;
        let diagnostics = live
            .diagnostics
            .iter()
            .map(|d| Issue {
                start: d.range.start as usize,
                end: d.range.end as usize,
                message: d.message.clone(),
                level: match d.level {
                    Severity::Error => bloom_cli_sdk::Severity::Error,
                    Severity::Warning => bloom_cli_sdk::Severity::Warning,
                    Severity::Info => bloom_cli_sdk::Severity::Info,
                },
                candidates: live
                    .alternatives
                    .iter()
                    .filter_map(|a| a.kind.clone())
                    .collect(),
                generated: generated.then_some(SourceId(live.input.origin)),
            })
            .collect::<Vec<_>>();
        if visible {
            self.parse.valid &= !live.partial;
            for mut d in diagnostics.clone() {
                d.start += start;
                d.end += start;
                self.parse.valid &= d.level != bloom_cli_sdk::Severity::Error;
                self.parse.diagnostics.push(d);
            }
        }
        let record = Arc::new(Record {
            identity,
            parent,
            kind: live.kind.unwrap_or_else(|| "error".into()),
            name: live.name,
            context: live.context,
            properties,
            contents,
            partial: live.partial,
            diagnostics,
            syntax,
            buds: buds.iter().map(|&id| self.label(id)).collect(),
            alternatives: live.alternatives.iter().map(|a| self.label(a.id)).collect(),
            generated: generated.then(|| Generated {
                source_id: SourceId(live.input.origin),
                source: live.input.read().into(),
            }),
            start,
            end,
        });
        self.parse.records.push(record.clone());
        if logical {
            self.parse.declarations.push(record)
        }
        for id in buds {
            let child = children.remove(&id).context("Unknown or repeated bud")?;
            self.visit(child, Some(identity), true, visible)?;
        }
        for id in embedded {
            if let Some(child) = children.remove(&id) {
                self.visit(child, Some(identity), false, visible)?;
            }
        }
        // A property alone does not publish a bud or contribute diagnostics.
        for id in referenced {
            if let Some(child) = children.remove(&id) {
                self.references.push_back((child, identity));
            }
        }
        for candidate in live.alternatives {
            self.visit(candidate, parent, false, false)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slices_preserve_origin_and_require_local_utf8_boundaries() -> Result<()> {
        let file = View::new("before 🌿 after");
        let leaf = file.slice(7..11)?;
        assert_eq!(leaf.read(), "🌿");
        assert_eq!(file.relative(&leaf)?, 7..11);
        assert!(leaf.slice(0..1).is_err());
        assert!(leaf.slice(0..5).is_err());
        assert!(leaf.relative(&file).is_err());
        assert!(file.relative(&View::new("🌿")).is_err());
        Ok(())
    }

    #[test]
    fn eager_and_lazy_buds_preserve_identity() -> Result<()> {
        let paths = crate::components::build(&["core", "rust", "mermaid", "demo"])?;
        let (catalog, runtime) = crate::guest::discover(paths)?;
        let session = Arc::new(Session {
            workspace: None,
            catalog: Arc::new(catalog),
            runtime,
            next_declaration: AtomicU32::new(1),
            next_source: AtomicU32::new(1),
        });
        let scope = Scope {
            session,
            depth: 0,
            context: None,
        };
        let bundle = scope.exact(View::new("bundle load"), "demo.bundle")?;
        let first = bundle.buds().map_err(anyhow::Error::msg)?;
        let second = bundle.buds().map_err(anyhow::Error::msg)?;
        assert_eq!(first.len(), 2);
        assert_eq!(second.len(), 2);
        for (a, b) in first.iter().zip(&second) {
            assert!(Arc::ptr_eq(
                a.guest.as_ref().unwrap(),
                b.guest.as_ref().unwrap()
            ));
        }
        let owner = &bundle.guest.as_ref().unwrap().component;
        assert!(Arc::ptr_eq(
            owner,
            &first[0].guest.as_ref().unwrap().component
        ));
        assert!(!Arc::ptr_eq(
            owner,
            &first[1].guest.as_ref().unwrap().component
        ));
        for (kind, text, eager) in [
            ("rust.function", "fn f() {\n  flowchart { a --> b }\n}", 1),
            ("demo.functions", "functions f, g", 0),
        ] {
            let live = scope.exact(View::new(text), kind)?;
            let guest = live.guest.as_ref().context("Missing declaration")?;
            assert!(guest.buds.get().is_none());
            assert_eq!(
                guest
                    .component
                    .lock()
                    .unwrap()
                    .store
                    .data()
                    .frame()?
                    .children
                    .len(),
                eager
            );
            let first = live.buds().map_err(anyhow::Error::msg)?;
            let again = live.buds().map_err(anyhow::Error::msg)?;
            assert_eq!(first.len(), if eager == 1 { 1 } else { 2 });
            assert_eq!(again.len(), first.len());
            for (i, (a, b)) in first.iter().zip(&again).enumerate() {
                assert_eq!(a.id, b.id);
                assert_eq!(a.name.as_deref(), (eager == 0).then(|| ["f", "g"][i]));
            }
        }
        Ok(())
    }
}

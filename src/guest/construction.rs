use super::{
    Discovery, Runtime, State,
    bloom::flora::construction::*,
    exports::bloom::flora::kinds_and_contexts::{Embedded, ParseNode, Snapshot},
};
use crate::example::Node;
use anyhow::{Context, Result, ensure};
use serde::Serialize;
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
    node: usize,
    buds: Vec<u32>,
}

// Each request owns a directory. Only metadata crosses stores, never a guest resource.
struct Session {
    runtime: Arc<Runtime>,
    directory: Mutex<Vec<Entry>>,
    source: String,
    nodes: Vec<Node>,
}

pub(super) struct Frame {
    session: Arc<Session>,
    parent: Option<u32>,
    identity: Option<u32>,
    slots: Vec<Option<usize>>,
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
    node: usize,
    kind: String,
}

pub fn construct(
    runtime: Arc<Runtime>,
    kind: String,
    source: String,
    nodes: &[Node],
) -> Result<Vec<DeclarationInfo>> {
    let session = Arc::new(Session {
        runtime,
        directory: Mutex::default(),
        source,
        nodes: nodes.to_vec(),
    });
    let mut root = Live::new(session, kind, 0, None, 0)?;
    let mut result = Vec::new();
    root.visit(&mut result)?;
    Ok(result)
}

impl Session {
    fn snapshot(&self, index: usize, parent: Option<u32>) -> (Snapshot, Vec<Option<usize>>) {
        let root = &self.nodes[index];
        let mut nodes = Vec::new();
        let mut slots = Vec::new();
        let mut skip = None;
        for (i, n) in self.nodes.iter().enumerate().skip(index) {
            if i != index && n.depth <= root.depth {
                break;
            }
            if skip.is_some_and(|depth| n.depth > depth) {
                continue;
            }
            skip = None;
            let child = if let (true, Some(context)) = (i != index, &n.context) {
                skip = Some(n.depth);
                let slot = slots.len() as u32;
                slots.push(Some(i));
                Some(Embedded {
                    slot,
                    target: n.kind.clone(),
                    context: context.clone(),
                })
            } else {
                None
            };
            nodes.push(ParseNode {
                depth: (n.depth - root.depth) as u32,
                kind: n.kind.clone(),
                field: n.field.clone(),
                named: n.named,
                start: (n.start - root.start) as u32,
                end: (n.end - root.start) as u32,
                child,
            });
        }
        (
            Snapshot {
                source: self.source[root.start..root.end].into(),
                nodes,
                parent,
                context: root.context.clone(),
            },
            slots,
        )
    }
}

impl Live {
    fn new(
        session: Arc<Session>,
        kind: String,
        node: usize,
        parent: Option<u32>,
        depth: usize,
    ) -> Result<Self> {
        ensure!(depth < 16, "Example nesting exceeds 16 declarations");
        let (owner, local) = kind.split_once('.').context("Unqualified kind")?;
        let runtime = &session.runtime;
        let component = runtime.components.get(owner).context("Unknown flora")?;
        let (input, slots) = session.snapshot(node, parent);
        // Use a fresh instance even for A → B → A. Wasm cannot synchronously
        // re-enter the still-active instance of A through its own imports.
        let mut store = Store::new(
            runtime.linker.engine(),
            State {
                ctx: WasiCtx::builder().build(),
                table: ResourceTable::new(),
                construction: Some(Frame {
                    session: session.clone(),
                    parent,
                    identity: None,
                    slots,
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
                &input,
            )?
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("Constructing {kind}"))?;
        selected.resource_drop(&mut store)?;
        let identity = api.flora_declaration().call_identity(&mut store, handle)?;
        ensure!(
            store.data().construction.as_ref().and_then(|f| f.identity) == Some(identity),
            "Unregistered declaration identity"
        );
        Ok(Self {
            store,
            bindings,
            handle,
            identity,
            node,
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
            .call_buds(&mut self.store, self.handle)?
            .into_iter()
            .map(|h| h.rep())
            .collect();
        let frame = self
            .store
            .data_mut()
            .construction
            .as_mut()
            .context("Missing construction frame")?;
        let context = frame.session.nodes[self.node].context.clone();
        let entry = frame.session.directory.lock().unwrap()[self.identity as usize - 1].clone();
        ensure!(
            entry.name == name,
            "Declaration name disagrees with directory"
        );
        output.push(DeclarationInfo {
            identity: self.identity,
            kind: self.kind.clone(),
            name,
            parent: frame.parent,
            context,
            contents,
            node: self.node,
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
impl HostDirectory for State {
    fn fresh(&mut self, _: Resource<Directory>, name: Option<String>) -> Result<u32, String> {
        let frame = self.construction.as_mut().ok_or("Outside construction")?;
        if frame.identity.is_some() {
            return Err("Already registered".into());
        }
        let mut entries = frame.session.directory.lock().unwrap();
        if entries.len() >= 64 {
            return Err("Example exceeds 64 declarations".into());
        }
        entries.push(Entry {
            parent: frame.parent,
            name,
        });
        frame.identity = Some(entries.len() as u32);
        Ok(entries.len() as u32)
    }
    fn lookup(&mut self, _: Resource<Directory>, id: u32) -> Option<Entry> {
        self.construction
            .as_ref()?
            .session
            .directory
            .lock()
            .ok()?
            .get(id.checked_sub(1)? as usize)
            .cloned()
    }
    fn drop(&mut self, _: Resource<Directory>) -> Result<()> {
        Ok(())
    }
}
impl HostBloomContext for State {
    fn instantiate_child(
        &mut self,
        _: Resource<BloomContext>,
        slot: u32,
    ) -> Result<Resource<Declaration>, String> {
        let frame = self.construction.as_mut().ok_or("Outside construction")?;
        let parent = frame.identity.ok_or("Register the parent first")?;
        let index = frame
            .slots
            .get_mut(slot as usize)
            .and_then(Option::take)
            .ok_or("Unknown or consumed child slot")?;
        let kind = frame.session.nodes[index].kind.clone();
        let child = Live::new(
            frame.session.clone(),
            kind,
            index,
            Some(parent),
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
    fn identity(&mut self, handle: Resource<Declaration>) -> u32 {
        handle.rep()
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

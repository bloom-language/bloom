use crate::catalog::{Catalog, ContextInfo, Kind, OptionInfo};
use anyhow::{Context, Result};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};
use wasmtime::component::HasSelf;
mod construction;
pub use construction::{DeclarationInfo, construct, construct_at, renumber};
use wasmtime::{
    Engine, Store,
    component::{Component, Linker, ResourceTable},
};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

wasmtime::component::bindgen!({ path: "wit", world: "discovery", with: {
    "bloom:flora/construction.parse-tree": construction::View,
    "bloom:flora/construction.grammar": construction::Syntax,
    "bloom:flora/construction.absolute-parse-location": construction::Location,
} });

struct State {
    ctx: WasiCtx,
    table: ResourceTable,
    construction: Option<construction::Frame>,
}
impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.ctx,
            table: &mut self.table,
        }
    }
}

pub struct Runtime {
    linker: Linker<State>,
    components: BTreeMap<String, Component>,
}

pub fn discover(paths: Vec<PathBuf>) -> Result<(Catalog, Arc<Runtime>)> {
    discover_named(paths.into_iter().map(|path| (None, path)))
}

pub fn discover_named(
    paths: impl IntoIterator<Item = (Option<String>, PathBuf)>,
) -> Result<(Catalog, Arc<Runtime>)> {
    let engine = Engine::default();
    let mut linker = Linker::new(&engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    Discovery::add_to_linker::<_, HasSelf<_>>(&mut linker, |s| s)?;
    let mut components = BTreeMap::new();
    let mut catalog = Catalog::default();
    for (expected, path) in paths {
        let component = Component::from_file(&engine, &path).with_context(|| {
            format!(
                "Cannot load {}. See bloom serve --help for build instructions",
                path.display()
            )
        })?;
        let owner = load(&linker, &component, &mut catalog, expected.as_deref())?;
        components.insert(owner, component);
    }
    catalog.link()?;
    Ok((catalog, Arc::new(Runtime { linker, components })))
}

// Discovery retains the compiled component, never its private store.
fn load(
    linker: &Linker<State>,
    component: &Component,
    catalog: &mut Catalog,
    expected: Option<&str>,
) -> Result<String> {
    let mut store = Store::new(
        linker.engine(),
        State {
            ctx: WasiCtx::builder().build(),
            table: ResourceTable::new(),
            construction: None,
        },
    );
    let bindings = Discovery::instantiate(&mut store, component, linker)?;
    let api = bindings.bloom_flora_kinds_and_contexts();
    let flora = api.call_create(&mut store)?;
    let owner = api.flora().call_name(&mut store, flora)?;
    if let Some(name) = expected {
        anyhow::ensure!(
            owner == name,
            "Bloom.toml selects {name} but the component exports {owner}"
        );
    }
    catalog.add_flora(&owner)?;
    for ctx in api.flora().call_contexts(&mut store, flora)? {
        let options = ctx
            .options
            .into_iter()
            .map(|o| OptionInfo {
                name: o.name,
                required: o.required,
                description: o.description,
            })
            .collect();
        catalog.add_context(
            &owner,
            &ctx.name,
            ContextInfo {
                options,
                ..Default::default()
            },
        )?;
    }
    let kinds = api.flora().call_kinds(&mut store, flora)?;
    flora.resource_drop(&mut store)?;
    for handle in kinds {
        let kind = api.kind();
        let name = kind.call_name(&mut store, handle)?;
        let supports = kind
            .call_contexts(&mut store, handle)?
            .into_iter()
            .map(|id| format!("{}.{}", id.flora, id.name))
            .collect();
        let resource = kind
            .call_grammar(
                &mut store,
                handle,
                wasmtime::component::Resource::new_borrow(0),
            )?
            .map_err(anyhow::Error::msg)?;
        let raw = store.data_mut().table.delete(resource)?.json;
        let grammar = serde_json::from_str(&raw)
            .with_context(|| format!("Invalid grammar JSON for {owner}.{name}"))?;
        handle.resource_drop(&mut store)?;
        catalog.add_kind(
            &owner,
            &name,
            Kind {
                supports,
                grammar,
                ..Default::default()
            },
        )?;
    }
    Ok(owner)
}

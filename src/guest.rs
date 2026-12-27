use crate::catalog::{Catalog, ContextInfo, Kind, OptionInfo};
use anyhow::{Context, Result};
use std::path::PathBuf;
use wasmtime::{
    Engine, Store,
    component::{Component, Linker, ResourceTable},
};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

wasmtime::component::bindgen!({ path: "wit", world: "discovery" });

struct State {
    ctx: WasiCtx,
    table: ResourceTable,
}
impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.ctx,
            table: &mut self.table,
        }
    }
}

pub fn discover(paths: Vec<PathBuf>) -> Result<Catalog> {
    let engine = Engine::default();
    let mut linker = Linker::new(&engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)?;
    let mut catalog = Catalog::default();
    for path in paths {
        let component = Component::from_file(&engine, &path).with_context(|| {
            format!(
                "Cannot load {}. See bloom serve --help for build instructions",
                path.display()
            )
        })?;
        load(&linker, &component, &mut catalog)
            .with_context(|| format!("Inspecting {}", path.display()))?;
    }
    catalog.link()?;
    Ok(catalog)
}

// No preopened files or inherited environment. Only owned vocabulary data
// survives discovery, so requests never have to re-enter a component.
fn load(linker: &Linker<State>, component: &Component, catalog: &mut Catalog) -> Result<()> {
    let mut store = Store::new(
        linker.engine(),
        State {
            ctx: WasiCtx::builder().build(),
            table: ResourceTable::new(),
        },
    );
    let bindings = Discovery::instantiate(&mut store, component, linker)?;
    let api = bindings.bloom_flora_kinds_and_contexts();
    let flora = api.call_create(&mut store)?;
    let owner = api.flora().call_name(&mut store, flora)?;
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
        let raw = kind.call_grammar_json(&mut store, handle)?;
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
    Ok(())
}

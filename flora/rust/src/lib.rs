use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "rust",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "function",
            supports: &[("core", "top-level")],
            construct: rust_item,
            grammar: include_str!("function.json")
        },
        Definition {
            name: "struct",
            supports: &[("core", "top-level")],
            construct: rust_item,
            grammar: include_str!("struct.json")
        },
    ],
});

fn rust_item(bloom: &BloomContext, ids: &Directory, input: &Snapshot) -> Result<Instance, String> {
    let name = input.direct("identifier").ok_or("Missing item name")?;
    let parent = ids.fresh(Some(name))?;

    let mut children = Vec::new();
    let mut contents = input.source.clone();
    for embedded in input.embedded() {
        let tree = input.handle.embedded_node(embedded)?;
        let child = bloom.instantiate_embedded(&parent, &tree, embedded, &[])?;
        let entry = ids.lookup(&child.identity()).ok_or("Unknown child")?;
        if entry.parent.as_ref() != Some(&parent) {
            return Err("Wrong enclosing item".into());
        }
        // Exercise the foreign handle while the parent is still being built.
        contents.push_str(&format!(
            "\n\n{}: {}",
            embedded.target.as_deref().unwrap(),
            child.contents()?
        ));
        children.push(child);
    }
    Ok(Instance {
        identity: parent,
        name: Some(name.into()),
        contents,
        children: children.into(),
    })
}

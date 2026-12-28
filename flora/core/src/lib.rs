use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "core",
    contexts: vec![
        Context {
            name: "requirement-body".into(),
            options: vec![]
        },
        Context {
            name: "top-level".into(),
            options: vec![]
        },
        Context {
            name: "code".into(),
            options: vec![]
        }
    ],
    kinds: &[Definition {
        name: "spec-requirement",
        supports: &[("core", "top-level")],
        construct: requirement,
        grammar: include_str!("requirement.json"),
    }],
});

fn requirement(
    bloom: &BloomContext,
    ids: &Directory,
    input: &Snapshot,
) -> Result<Instance, String> {
    let name = input
        .direct("identifier")
        .ok_or("Missing requirement name")?;
    let parent = ids.fresh(Some(name))?;
    let mut intents = Vec::new();
    let mut children = Vec::new();
    for node in &input.nodes {
        if node.kind == "intent" {
            // The paragraph parser has already matched the two delimiter runs.
            let quoted = input.text(node);
            let width = quoted.bytes().take_while(|&b| b == b'\'').count();
            let body = &quoted[width..quoted.len() - width];
            intents.push(if width > 2 { body.trim() } else { body });
        } else if node.target.is_some() {
            let tree = input.handle.embedded_node(node)?;
            children.push(bloom.instantiate_embedded(&parent, &tree, node, &[])?);
        }
    }
    if intents.is_empty() {
        return Err("Missing requirement intent".into());
    }
    Ok(Instance {
        identity: parent,
        name: Some(name.into()),
        contents: intents.join("\n\n"),
        children: children.into(),
    })
}

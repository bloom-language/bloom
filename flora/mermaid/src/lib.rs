use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "mermaid",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "flowchart",
            supports: &[("core", "code"), ("core", "top-level")],
            construct: diagram,
            grammar: include_str!("flowchart.json")
        },
        Definition {
            name: "sequence-diagram",
            supports: &[("core", "top-level")],
            construct: diagram,
            grammar: include_str!("sequence.json")
        },
    ],
});

fn diagram(_: &BloomContext, ids: &Directory, input: &Snapshot) -> Result<Instance, String> {
    let statements = input
        .nodes
        .iter()
        .filter(|n| n.depth == 1 && n.named)
        .map(|n| input.text(n))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Instance {
        identity: ids.fresh(None)?,
        name: None,
        contents: statements,
        children: Buds::default(),
    })
}

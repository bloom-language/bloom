use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "core",
    contexts: vec![Context {
        name: "code".into(),
        options: vec![]
    }],
    kinds: &[Definition {
        name: "spec-requirement",
        supports: &[],
        construct: requirement,
        grammar: include_str!("requirement.json"),
    }],
});

fn requirement(_: &BloomContext, ids: &Directory, input: &Snapshot) -> Result<Instance, String> {
    let name = input
        .direct("identifier")
        .ok_or("Missing requirement name")?;
    let intent = input.direct("intent").ok_or("Missing intent")?;
    Ok(Instance {
        identity: ids.fresh(Some(name))?,
        name: Some(name.into()),
        contents: intent
            .strip_prefix("''")
            .and_then(|s| s.strip_suffix("''"))
            .ok_or("Expected quoted intent")?
            .into(),
        children: Buds::default(),
    })
}

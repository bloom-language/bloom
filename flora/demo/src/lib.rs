//! Opt-in fixtures for ambiguous paragraphs and lazy expansion.
use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "demo",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "functions",
            supports: &[("core", "top-level")],
            construct: functions,
            grammar: include_str!(concat!(env!("OUT_DIR"), "/functions.json"))
        },
        Definition {
            name: "chart",
            supports: &[("core", "code"), ("core", "top-level")],
            construct: chart,
            grammar: include_str!("chart.json")
        },
    ]
});

fn chart(_: &BloomContext, ids: &Directory, input: &Snapshot) -> Result<Instance, String> {
    Ok(Instance {
        identity: ids.fresh(None)?,
        name: None,
        contents: input.source.clone(),
        children: Buds::default(),
    })
}

fn functions(_: &BloomContext, ids: &Directory, input: &Snapshot) -> Result<Instance, String> {
    let names: Vec<_> = input
        .nodes
        .iter()
        .filter(|n| n.kind == "identifier")
        .map(|n| input.text(n).to_owned())
        .collect();
    let charts = input.nodes.iter().any(|n| n.kind == "with charts");
    let children = Buds::lazy(move |bloom, parent| {
        let target = VocabularyKind::qualified("rust.function")?;
        let grammar = bloom.grammar_for(&target)?;
        let mut children = vec![];
        for name in &names {
            let source = if charts {
                format!("fn {name}() {{\n    flowchart {{ a --> b }}\n}}")
            } else {
                format!("fn {name}() {{}}")
            };
            let tree = bloom.parse(&grammar, &source)?;
            children.push(bloom.instantiate_child(
                &target,
                &tree,
                parent,
                Some(name),
                None,
                &[],
            )?);
        }
        Ok(children)
    });
    Ok(Instance {
        identity: ids.fresh(None)?,
        name: None,
        contents: input.source.clone(),
        children,
    })
}

use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "mermaid",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "flowchart",
            supports: &[("core", "code")],
            grammar: include_str!("flowchart.json")
        },
        Definition {
            name: "sequence-diagram",
            supports: &[],
            grammar: include_str!("sequence.json")
        },
    ],
});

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
        grammar: include_str!("requirement.json"),
    }],
});

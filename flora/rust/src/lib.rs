use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "rust",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "function",
            supports: &[],
            grammar: include_str!("function.json")
        },
        Definition {
            name: "struct",
            supports: &[],
            grammar: include_str!("struct.json")
        },
    ],
});

//! Discovery-only bindings. The host retains kind handles independently of the flora.
wit_bindgen::generate!({
    path: "../../wit",
    world: "discovery",
    pub_export_macro: true,
});

pub use exports::bloom::flora::kinds_and_contexts::*;

pub struct Vocabulary {
    pub name: &'static str,
    pub contexts: Vec<Context>,
    pub kinds: &'static [Definition],
}

#[derive(Clone, Copy)]
pub struct Definition {
    pub name: &'static str,
    pub supports: &'static [(&'static str, &'static str)],
    pub grammar: &'static str,
}

impl GuestFlora for Vocabulary {
    fn name(&self) -> String {
        self.name.into()
    }
    fn contexts(&self) -> Vec<Context> {
        self.contexts.clone()
    }
    fn kinds(&self) -> Vec<Kind> {
        self.kinds.iter().copied().map(Kind::new).collect()
    }
}

impl GuestKind for Definition {
    fn name(&self) -> String {
        self.name.into()
    }
    fn contexts(&self) -> Vec<ContextId> {
        self.supports
            .iter()
            .map(|&(flora, name)| ContextId {
                flora: flora.into(),
                name: name.into(),
            })
            .collect()
    }
    fn grammar_json(&self) -> String {
        self.grammar.into()
    }
}

#[macro_export]
macro_rules! export_flora {
    ($vocabulary:expr) => {
        struct Component;
        impl $crate::Guest for Component {
            type Flora = $crate::Vocabulary;
            type Kind = $crate::Definition;
            fn create() -> $crate::Flora { $crate::Flora::new($vocabulary) }
        }
        $crate::export!(Component with_types_in bloom_sdk);
    };
}

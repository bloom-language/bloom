//! Guest helpers for vocabulary discovery and example construction.
wit_bindgen::generate!({
    path: "../../wit",
    world: "discovery",
    pub_export_macro: true,
});

pub use exports::bloom::flora::kinds_and_contexts::*;

pub use bloom::flora::construction::{BloomContext, Declaration, Directory};

/// The host supplies the exact selected subtree. Child slots are opaque:
/// only the host can turn one into a handle to another component.
impl Snapshot {
    pub fn text(&self, node: &ParseNode) -> &str {
        &self.source[node.start as usize..node.end as usize]
    }

    pub fn direct(&self, kind: &str) -> Option<&str> {
        self.nodes
            .iter()
            .find(|n| n.depth == 1 && n.named && n.kind == kind)
            .map(|n| self.text(n))
    }

    pub fn embedded(&self) -> impl Iterator<Item = &Embedded> {
        self.nodes.iter().filter_map(|node| node.child.as_ref())
    }
}

pub struct Instance {
    pub identity: u32,
    pub name: Option<String>,
    pub contents: String,
    pub children: Vec<Declaration>,
}

impl GuestFloraDeclaration for Instance {
    fn identity(&self) -> u32 {
        self.identity
    }
    fn name(&self) -> Option<String> {
        self.name.clone()
    }
    fn contents(&self) -> Result<String, String> {
        Ok(self.contents.clone())
    }
    fn buds(&self) -> Vec<Declaration> {
        self.children.iter().map(Declaration::clone).collect()
    }
}

pub type Constructor = fn(&BloomContext, &Directory, &Snapshot) -> Result<Instance, String>;

pub struct Vocabulary {
    pub name: &'static str,
    pub contexts: Vec<Context>,
    pub kinds: &'static [Definition],
}

#[derive(Clone, Copy)]
pub struct Definition {
    pub name: &'static str,
    pub supports: &'static [(&'static str, &'static str)],
    pub construct: Constructor,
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
    fn instantiate(
        &self,
        bloom: &BloomContext,
        ids: &Directory,
        input: Snapshot,
    ) -> Result<FloraDeclaration, String> {
        (self.construct)(bloom, ids, &input).map(FloraDeclaration::new)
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
            type FloraDeclaration = $crate::Instance;
            type Flora = $crate::Vocabulary;
            type Kind = $crate::Definition;
            fn create() -> $crate::Flora { $crate::Flora::new($vocabulary) }
        }
        $crate::export!(Component with_types_in bloom_sdk);
    };
}

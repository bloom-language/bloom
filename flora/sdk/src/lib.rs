//! Guest helpers for vocabulary discovery and example construction.
wit_bindgen::generate!({
    path: "../../wit",
    world: "discovery",
    pub_export_macro: true,
});

pub use exports::bloom::flora::kinds_and_contexts::*;

pub use bloom::flora::construction::{
    BloomContext, ContextId, Declaration, Directory, FreshId, Grammar, LinkOption, Ordering,
    ParseOrigin, ParseSpan, ParseTree, VocabularyKind,
};
pub use bloom_tree::{Node, Tree};

pub struct Snapshot {
    pub tree: Tree,
    pub parent: Option<FreshId>,
    pub handle: ParseTree,
    pub context: Option<ContextId>,
    pub options: Vec<LinkOption>,
}

impl std::ops::Deref for Snapshot {
    type Target = Tree;
    fn deref(&self) -> &Tree {
        &self.tree
    }
}

impl LinkOption {
    pub fn new(key: &str, value: &str) -> Self {
        use bloom::flora::construction::{OptionName, OptionValue};
        Self {
            key: OptionName { text: key.into() },
            value: OptionValue { text: value.into() },
        }
    }
}

impl ParseTree {
    pub fn decode(&self) -> Result<Tree, String> {
        serde_json::from_str(&self.json()).map_err(|e| e.to_string())
    }
    pub fn embedded_node(&self, node: &Node) -> Result<ParseTree, String> {
        self.subtree_from_json(&serde_json::to_string(node).map_err(|e| e.to_string())?)
    }
}

impl PartialEq for FreshId {
    fn eq(&self, other: &Self) -> bool {
        matches!(self.ord(other), Ordering::EqualTo)
    }
}
impl Eq for FreshId {}
impl std::hash::Hash for FreshId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(FreshId::hash(self))
    }
}

impl VocabularyKind {
    pub fn qualified(id: &str) -> Result<Self, String> {
        let (flora, path) = id.split_once('.').ok_or("Unqualified kind")?;
        Ok(Self {
            flora: flora.into(),
            kind: path.split('.').map(String::from).collect(),
        })
    }
}

impl BloomContext {
    pub fn instantiate_embedded(
        &self,
        parent: &FreshId,
        tree: &ParseTree,
        root: &Node,
        options: &[LinkOption],
    ) -> Result<Declaration, String> {
        let (flora, name) = root
            .context
            .as_deref()
            .and_then(|id| id.split_once('.'))
            .ok_or("Missing context")?;
        let context = ContextId {
            flora: flora.into(),
            name: name.into(),
        };
        self.instantiate_child(
            &VocabularyKind::qualified(root.target.as_deref().ok_or("Missing target")?)?,
            tree,
            parent,
            None,
            Some(&context),
            options,
        )
    }
}

type BuildBuds = dyn Fn(&BloomContext, &FreshId) -> Result<Vec<Declaration>, String>;

/// The first enumeration (including a failure) is memoized per instance.
#[derive(Default)]
pub struct Buds {
    cached: std::cell::OnceCell<Result<Vec<Declaration>, String>>,
    build: Option<Box<BuildBuds>>,
}
impl From<Vec<Declaration>> for Buds {
    fn from(handles: Vec<Declaration>) -> Self {
        Self {
            cached: Ok(handles).into(),
            build: None,
        }
    }
}
impl Buds {
    pub fn lazy(
        f: impl Fn(&BloomContext, &FreshId) -> Result<Vec<Declaration>, String> + 'static,
    ) -> Self {
        Self {
            build: Some(Box::new(f)),
            ..Self::default()
        }
    }
}
pub struct Instance {
    pub identity: FreshId,
    pub name: Option<String>,
    pub contents: String,
    pub children: Buds,
}

impl GuestFloraDeclaration for Instance {
    fn identity(&self) -> FreshId {
        self.identity.clone()
    }
    fn name(&self) -> Option<String> {
        self.name.clone()
    }
    fn contents(&self) -> Result<String, String> {
        Ok(self.contents.clone())
    }
    fn buds(&self, bloom: &BloomContext) -> Result<Vec<Declaration>, String> {
        let buds = self
            .children
            .cached
            .get_or_init(|| match &self.children.build {
                Some(build) => build(bloom, &self.identity),
                None => Ok(vec![]),
            });
        buds.as_ref()
            .map(|list| list.iter().map(Declaration::clone).collect())
            .map_err(Clone::clone)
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
        parent: Option<FreshId>,
        context: Option<ContextId>,
        options: Vec<LinkOption>,
        input: &ParseTree,
    ) -> Result<FloraDeclaration, String> {
        let input = Snapshot {
            tree: input.decode()?,
            handle: input.clone(),
            parent,
            context,
            options,
        };
        (self.construct)(bloom, ids, &input).map(FloraDeclaration::new)
    }
    fn grammar(&self, bloom: &BloomContext) -> Result<Grammar, String> {
        bloom.create_grammar_from_json(self.grammar)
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

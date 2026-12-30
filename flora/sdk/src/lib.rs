//! Guest helpers for vocabulary discovery and example construction.
wit_bindgen::generate!({
    path: "../../wit",
    world: "discovery",
    pub_export_macro: true,
});

pub use exports::bloom::flora::kinds_and_contexts::*;

pub use bloom::flora::construction::{
    Attachment, AttachmentKind, BloomContext, ContextId, Declaration, DeclarationRegion,
    Diagnostic, Outline, OutlineContent, OutlineFingerprints, OutlineId, OutlineLabel,
    OutlineProviderId, RegionMode, SelectorStep, Severity, Source, Span, TokenHighlight,
    VocabularyKind,
};

impl VocabularyKind {
    pub fn qualified(id: &str) -> Result<Self, String> {
        let (flora, path) = id.split_once('.').ok_or("Unqualified kind")?;
        Ok(Self {
            flora: flora.into(),
            kind: path.split('.').map(String::from).collect(),
        })
    }
}

use std::cell::RefCell;

pub type Child = FloraDeclarationChild;
type BuildBuds = dyn FnOnce(&BloomContext) -> Result<Vec<Child>, String>;

/// Bloom asks once and memoizes the returned wrappers, including failures.
#[derive(Default)]
pub struct Buds(Option<Box<BuildBuds>>);
impl From<Vec<Declaration>> for Buds {
    fn from(handles: Vec<Declaration>) -> Self {
        Self::mixed(handles.into_iter().map(Child::Wrapped).collect())
    }
}
impl Buds {
    pub fn mixed(children: Vec<Child>) -> Self {
        Self::lazy(move |_| Ok(children))
    }
    pub fn lazy(f: impl FnOnce(&BloomContext) -> Result<Vec<Child>, String> + 'static) -> Self {
        Self(Some(Box::new(f)))
    }
}

pub enum Property {
    Outline(OutlineId),
    Text(String),
    Bool(bool),
    Number(serde_json::Number),
    Null,
    Declaration(Declaration),
    Local(Instance),
    List(Vec<Property>),
    Object(Vec<(String, Property)>),
}
impl Property {
    fn build(self) -> PropertyValue {
        match self {
            Self::Outline(id) => PropertyValue::OutlineRef(id),
            Self::Text(value) => {
                PropertyValue::Json(serde_json::to_string(&value).expect("strings serialize"))
            }
            Self::Bool(value) => {
                PropertyValue::Json(serde_json::to_string(&value).expect("booleans serialize"))
            }
            Self::Number(value) => {
                PropertyValue::Json(serde_json::to_string(&value).expect("numbers serialize"))
            }
            Self::Null => PropertyValue::Json(serde_json::to_string(&()).expect("unit serializes")),
            Self::Declaration(d) => PropertyValue::DeclarationRef(Child::Wrapped(d)),
            Self::Local(d) => PropertyValue::DeclarationRef(d.local()),
            Self::List(items) => {
                PropertyValue::Sequence(PropertyList::new(Items(RefCell::new(items))))
            }
            Self::Object(fields) => {
                PropertyValue::Object(PropertyObject::new(Fields(RefCell::new(fields))))
            }
        }
    }
}
pub struct Items(RefCell<Vec<Property>>);
impl GuestPropertyList for Items {
    fn items(&self) -> Vec<PropertyValue> {
        self.0.take().into_iter().map(Property::build).collect()
    }
}
pub struct Fields(RefCell<Vec<(String, Property)>>);
impl GuestPropertyObject for Fields {
    fn fields(&self) -> Vec<(String, PropertyValue)> {
        self.0
            .take()
            .into_iter()
            .map(|(key, value)| (key, value.build()))
            .collect()
    }
}

pub struct Instance {
    kind: String,
    input: Source,
    pub name: Option<String>,
    pub contents: String,
    pub children: Buds,
    pub syntax: Vec<SyntaxElement>,
    pub diagnostics: Vec<Diagnostic>,
    pub properties: Vec<(String, Property)>,
    pub partial: bool,
}

impl Instance {
    pub fn new(kind: &str, input: Source, contents: String) -> Self {
        Self {
            kind: kind.into(),
            input,
            contents,
            name: None,
            children: Buds::default(),
            syntax: vec![],
            diagnostics: vec![],
            properties: vec![],
            partial: false,
        }
    }

    pub fn local(self) -> Child {
        Child::Local(self.export())
    }
    fn export(self) -> FloraDeclaration {
        FloraDeclaration::new(Exported(RefCell::new(self)))
    }
}

/// Transfer owned resources out of the guest on first demand. The host
/// retains the results, so no guest handle table or ID protocol is needed.
pub struct Exported(RefCell<Instance>);
impl GuestFloraDeclaration for Exported {
    fn kind(&self) -> String {
        self.0.borrow().kind.clone()
    }
    fn input(&self) -> Source {
        self.0.borrow().input.clone()
    }
    fn partial_parse(&self) -> bool {
        self.0.borrow().partial
    }
    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.0.borrow().diagnostics.clone()
    }
    fn properties(&self) -> Result<Vec<(String, PropertyValue)>, String> {
        let mut d = self.0.borrow_mut();
        Ok(d.properties
            .drain(..)
            .map(|(key, v)| (key, v.build()))
            .collect())
    }
    fn syntax(&self) -> Vec<SyntaxElement> {
        std::mem::take(&mut self.0.borrow_mut().syntax)
    }
    fn name(&self) -> Option<String> {
        self.0.borrow().name.clone()
    }
    fn contents(&self) -> Result<String, String> {
        Ok(self.0.borrow().contents.clone())
    }
    fn buds(&self, bloom: &BloomContext) -> Result<Vec<Child>, String> {
        let build = self.0.borrow_mut().children.0.take();
        match build {
            Some(f) => f(bloom),
            None => Ok(vec![]),
        }
    }
}

#[cfg(feature = "pulldown-cmark")]
pub mod directives;
mod outline;
mod parser;
pub use outline::*;
pub use parser::Parser;
pub type Read = fn(&mut Parser<'_>) -> Result<(), String>;

pub struct Vocabulary {
    pub name: &'static str,
    pub contexts: Vec<Context>,
    pub kinds: &'static [Definition],
    pub providers: &'static [Provider],
}

#[derive(Clone, Copy)]
pub struct Definition {
    pub name: &'static str,
    pub supports: &'static [(&'static str, &'static str)],
    pub parse: Read,
    pub grammar: Option<&'static str>,
}

impl GuestFlora for Vocabulary {
    fn outline_providers(&self) -> Vec<OutlineProvider> {
        self.providers
            .iter()
            .copied()
            .map(OutlineProvider::new)
            .collect()
    }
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
    fn parse_declaration(&self, bloom: &BloomContext, input: &Source) -> Option<FloraDeclaration> {
        Parser::run(bloom, input, self.name, self.parse).map(Instance::export)
    }
    fn grammar(&self) -> Option<String> {
        self.grammar.map(String::from)
    }
}

#[macro_export]
macro_rules! export_flora {
    ($vocabulary:expr) => {
        struct Component;
        impl $crate::Guest for Component {
            type FloraDeclaration = $crate::Exported;
            type PropertyList = $crate::Items;
            type PropertyObject = $crate::Fields;
            type Flora = $crate::Vocabulary;
            type Kind = $crate::Definition;
            type FloraOutlineContent = $crate::OutlineNode;
            type OutlineProvider = $crate::Provider;
            fn create() -> $crate::Flora { $crate::Flora::new($vocabulary) }
        }
        $crate::export!(Component with_types_in bloom_flora_sdk);
    };
}

//! Guest helpers for vocabulary discovery and example construction.
wit_bindgen::generate!({
    path: "../../wit",
    world: "discovery",
    pub_export_macro: true,
});

pub use exports::bloom::flora::kinds_and_contexts::*;

pub use bloom::flora::construction::{
    BloomContext, ContextId, Declaration, Diagnostic, Directory, FreshId, Ordering, PropertyValue,
    Severity, Source, Span, SyntaxElement, TokenHighlight, VocabularyKind,
};
pub use serde_json::{Value, json};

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

type BuildBuds = dyn Fn(&BloomContext) -> Result<Vec<Declaration>, String>;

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
    pub fn lazy(f: impl Fn(&BloomContext) -> Result<Vec<Declaration>, String> + 'static) -> Self {
        Self {
            build: Some(Box::new(f)),
            ..Self::default()
        }
    }
}
/// Use JSON for plain subtrees and handles wherever a declaration occurs.
pub enum Property {
    Data(Value),
    Declaration(Declaration),
    List(Vec<Property>),
    Object(Vec<(String, Property)>),
}
impl Property {
    fn build(&self) -> Result<PropertyValue, String> {
        match self {
            Self::Data(value) => PropertyValue::from_json(&value.to_string()),
            Self::Declaration(d) => Ok(PropertyValue::from_declaration(d)),
            Self::List(items) => Ok(PropertyValue::sequence(
                items.iter().map(Self::build).collect::<Result<_, _>>()?,
            )),
            Self::Object(fields) => PropertyValue::object(build_fields(fields)?),
        }
    }
}
fn build_fields(fields: &[(String, Property)]) -> Result<Vec<(String, PropertyValue)>, String> {
    fields
        .iter()
        .map(|(key, value)| Ok((key.clone(), value.build()?)))
        .collect()
}

pub struct Instance {
    pub identity: FreshId,
    pub name: Option<String>,
    pub contents: String,
    pub children: Buds,
    pub syntax: Vec<SyntaxElement>,
    pub diagnostics: Vec<Diagnostic>,
    pub properties: Value,
    pub extra_properties: Vec<(String, Property)>,
    pub partial: bool,
}

impl Instance {
    pub fn new(identity: FreshId, contents: String) -> Self {
        Self {
            identity,
            contents,
            name: None,
            children: Buds::default(),
            syntax: vec![],
            diagnostics: vec![],
            properties: json!({}),
            extra_properties: vec![],
            partial: false,
        }
    }
}

impl GuestFloraDeclaration for Instance {
    fn partial_parse(&self) -> bool {
        self.partial
    }
    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics.clone()
    }
    fn properties(&self) -> Result<Vec<(String, PropertyValue)>, String> {
        let mut fields = vec![];
        for (key, value) in self
            .properties
            .as_object()
            .ok_or("Expected property object")?
        {
            fields.push((key.clone(), PropertyValue::from_json(&value.to_string())?));
        }
        fields.extend(build_fields(&self.extra_properties)?);
        Ok(fields)
    }
    fn syntax(&self) -> Vec<SyntaxElement> {
        self.syntax
            .iter()
            .map(|s| match s {
                SyntaxElement::Token(t) => SyntaxElement::Token(t.clone()),
                SyntaxElement::Embedded(d) => SyntaxElement::Embedded(d.clone()),
            })
            .collect()
    }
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
                Some(build) => build(bloom),
                None => Ok(vec![]),
            });
        buds.as_ref()
            .map(|list| list.iter().map(Declaration::clone).collect())
            .map_err(Clone::clone)
    }
}

mod parser;
pub use parser::Parser;
pub type Read = fn(&mut Parser<'_>) -> Result<(), String>;

pub struct Vocabulary {
    pub name: &'static str,
    pub contexts: Vec<Context>,
    pub kinds: &'static [Definition],
}

#[derive(Clone, Copy)]
pub struct Definition {
    pub name: &'static str,
    pub supports: &'static [(&'static str, &'static str)],
    pub parse: Read,
    pub grammar: Option<&'static str>,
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
    fn parse_declaration(
        &self,
        bloom: &BloomContext,
        identity: FreshId,
        input: &Source,
    ) -> Option<FloraDeclaration> {
        Parser::run(bloom, identity, input, self.parse).map(FloraDeclaration::new)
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
            type FloraDeclaration = $crate::Instance;
            type Flora = $crate::Vocabulary;
            type Kind = $crate::Definition;
            fn create() -> $crate::Flora { $crate::Flora::new($vocabulary) }
        }
        $crate::export!(Component with_types_in bloom_sdk);
    };
}

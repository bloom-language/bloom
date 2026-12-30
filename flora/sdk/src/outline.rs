use super::*;

#[derive(Clone, Copy)]
pub struct Provider {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub read: fn(&BloomContext, &Source) -> Result<OutlineNode, String>,
}

impl GuestOutlineProvider for Provider {
    fn name(&self) -> String {
        self.name.into()
    }
    fn extensions(&self) -> Vec<String> {
        self.extensions.iter().map(|s| s.to_string()).collect()
    }
    fn outline_source(
        &self,
        bloom: &BloomContext,
        input: &Source,
    ) -> Result<FloraOutlineContent, String> {
        (self.read)(bloom, input).map(FloraOutlineContent::new)
    }
}

pub struct OutlineNode {
    pub name_span: Option<Span>,
    pub regions: Vec<DeclarationRegion>,
    pub attachments: Vec<Attachment>,
    pub diagnostics: Vec<Diagnostic>,
    pub fingerprints: Option<OutlineFingerprints>,
    kind: String,
    pub name: Option<Vec<String>>,
    input: Source,
    children: RefCell<Vec<FloraOutlineContentChild>>,
}

impl OutlineNode {
    pub fn new(kind: &str, name: Option<String>, input: Source) -> Self {
        Self {
            name_span: None,
            regions: vec![],
            attachments: vec![],
            diagnostics: vec![],
            fingerprints: None,
            kind: kind.into(),
            name: name.map(|s| vec![s]),
            input,
            children: RefCell::default(),
        }
    }
    pub fn push(&mut self, node: Self) {
        self.children
            .get_mut()
            .push(FloraOutlineContentChild::Local(FloraOutlineContent::new(
                node,
            )));
    }
    pub fn embed(&mut self, node: OutlineContent) {
        self.children
            .get_mut()
            .push(FloraOutlineContentChild::Wrapped(node));
    }
}

impl GuestFloraOutlineContent for OutlineNode {
    fn name_span(&self) -> Option<Span> {
        self.name_span
    }
    fn declaration_regions(&self) -> Vec<DeclarationRegion> {
        self.regions.clone()
    }
    fn attachments(&self) -> Vec<Attachment> {
        self.attachments.clone()
    }
    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics.clone()
    }
    fn fingerprints(&self) -> Option<OutlineFingerprints> {
        self.fingerprints.clone()
    }
    fn kind(&self) -> String {
        self.kind.clone()
    }
    fn name(&self) -> Option<Vec<String>> {
        self.name.clone()
    }
    fn input(&self) -> Source {
        self.input.clone()
    }
    fn children(&self) -> Vec<FloraOutlineContentChild> {
        self.children.take()
    }
}

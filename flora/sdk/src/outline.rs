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
    fn outline_source(&self, bloom: &BloomContext, input: &Source) -> Result<FloraOutline, String> {
        (self.read)(bloom, input).map(FloraOutline::new)
    }
}

pub struct OutlineNode {
    kind: String,
    name: Option<Vec<String>>,
    input: Source,
    children: RefCell<Vec<FloraOutlineChild>>,
}

impl OutlineNode {
    pub fn new(kind: &str, name: Option<String>, input: Source) -> Self {
        Self {
            kind: kind.into(),
            name: name.map(|s| vec![s]),
            input,
            children: RefCell::default(),
        }
    }
    pub fn push(&mut self, node: Self) {
        self.children
            .get_mut()
            .push(FloraOutlineChild::Local(FloraOutline::new(node)));
    }
    pub fn embed(&mut self, node: Outline) {
        self.children
            .get_mut()
            .push(FloraOutlineChild::Wrapped(node));
    }
}

impl GuestFloraOutline for OutlineNode {
    fn kind(&self) -> String {
        self.kind.clone()
    }
    fn name(&self) -> Option<Vec<String>> {
        self.name.clone()
    }
    fn input(&self) -> Source {
        self.input.clone()
    }
    fn children(&self) -> Vec<FloraOutlineChild> {
        self.children.take()
    }
}

//! Optional cursor for small handwritten parsers. Consuming the first token
//! commits to recovery. Implement GuestKind directly for other strategies.
use super::*;

pub struct Parser<'a> {
    pub bloom: &'a BloomContext,
    pub input: &'a Source,
    pub text: String,
    pub instance: Instance,
    pos: usize,
}

impl<'a> Parser<'a> {
    /// Keep the items parsed so far even when the declaration is partial.
    pub fn list_property(
        &mut self,
        name: &str,
        parse: impl FnOnce(&mut Self, &mut Vec<Property>) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut items = vec![];
        let result = parse(self, &mut items);
        self.instance
            .properties
            .push((name.into(), Property::List(items)));
        result
    }
    pub(crate) fn run(
        bloom: &'a BloomContext,
        input: &'a Source,
        kind: &str,
        read: Read,
    ) -> Option<Instance> {
        let text = input.text();
        let mut p = Self {
            bloom,
            input,
            instance: Instance::new(kind, input.clone(), text.clone()),
            text,
            pos: 0,
        };
        let result = read(&mut p).and_then(|_| {
            if p.rest().is_empty() {
                Ok(())
            } else {
                Err("Unexpected trailing input".into())
            }
        });
        if let Err(message) = result {
            if p.pos == 0 {
                return None;
            }
            let start = p.offset();
            let end = start + p.rest().chars().next().map_or(0, char::len_utf8);
            p.instance.diagnostics.push(Diagnostic {
                range: span(start, end),
                level: Severity::Error,
                message,
            });
            p.instance.partial = true;
        }
        Some(p.instance)
    }
    pub fn rest(&self) -> &str {
        self.text[self.pos..].trim_start()
    }
    pub fn offset(&self) -> usize {
        self.text.len() - self.rest().len()
    }
    pub fn take(&mut self, len: usize, capture: &str) -> String {
        let start = self.offset();
        self.pos = start + len;
        self.instance
            .syntax
            .push(SyntaxElement::Token(TokenHighlight {
                range: span(start, self.pos),
                capture: capture.into(),
            }));
        self.text[start..self.pos].into()
    }
    pub fn eat(&mut self, text: &str, capture: &str) -> bool {
        let Some(after) = self.rest().strip_prefix(text) else {
            return false;
        };
        if text.ends_with(word) && after.starts_with(word) {
            return false;
        }
        self.take(text.len(), capture);
        true
    }
    pub fn require(&mut self, text: &str, capture: &str) -> Result<(), String> {
        if self.eat(text, capture) {
            Ok(())
        } else {
            Err(format!("Expected {text}"))
        }
    }
    pub fn ident(&mut self, capture: &str) -> Result<String, String> {
        let len = self.rest().chars().take_while(|c| word(*c)).count();
        if len == 0 || self.rest().as_bytes()[0].is_ascii_digit() {
            return Err("Expected identifier".into());
        }
        Ok(self.take(len, capture))
    }
    pub fn punct(&mut self, s: &str) -> Result<(), String> {
        self.require(s, "punctuation.bracket")
    }
    /// The enclosing declaration owns the braces. Delegate its body to
    /// Bloom, retaining syntax even if the closing brace is still missing.
    pub fn body(&mut self, context: &str) -> Result<Vec<Declaration>, String> {
        self.punct("{")?;
        let start = self.pos;
        let rest = self.text[start..].trim_end();
        let end = start + rest.strip_suffix('}').unwrap_or(rest).len();
        let body = &self.text[start..end];
        if !body.trim().is_empty() && !body.trim_start_matches([' ', '\t', '\r']).starts_with('\n')
        {
            return Err("Expected a newline before the first paragraph".into());
        }
        let (flora, name) = context.split_once('.').ok_or("Invalid context")?;
        let children = self.bloom.parse_declarations(
            &ContextId {
                flora: flora.into(),
                name: name.into(),
            },
            &self.input.slice(span(start, end))?,
        );
        for child in &children {
            self.instance
                .syntax
                .push(SyntaxElement::Embedded(Child::Wrapped(child.clone())));
        }
        self.pos = end;
        Ok(children)
    }
}
fn span(start: usize, end: usize) -> Span {
    Span {
        start: start as u32,
        end: end as u32,
    }
}
fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

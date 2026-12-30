use bloom_sdk::*;
use pulldown_cmark::{CodeBlockKind, Event, Parser as Markdown, Tag, TagEnd};

/// A minimal provider demonstrating local headings and foreign subtrees.
/// Only delegate contiguous, unmodified code. No reconstructed offsets.
pub fn markdown(bloom: &BloomContext, input: &Source) -> Result<OutlineNode, String> {
    let mut root = OutlineNode::new("document", None, input.clone());
    let text = input.text();
    let mut events = Markdown::new(&text).into_offset_iter();
    while let Some((event, r)) = events.next() {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                let mut title = String::new();
                for (event, _) in events.by_ref() {
                    match event {
                        Event::Text(s) | Event::Code(s) => title.push_str(&s),
                        Event::End(TagEnd::Heading(_)) => break,
                        _ => {}
                    }
                }
                root.push(OutlineNode::new(
                    "heading",
                    Some(title),
                    input.slice(Span {
                        start: r.start as u32,
                        end: r.end as u32,
                    })?,
                ));
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(lang))) if lang.trim() == "rust" => {
                let mut ranges = vec![];
                for (event, range) in events.by_ref() {
                    match event {
                        Event::Text(_) => ranges.push(range),
                        Event::End(TagEnd::CodeBlock) => break,
                        _ => {}
                    }
                }
                if let (Some(first), Some(last)) = (ranges.first(), ranges.last()) {
                    let source = input.slice(Span {
                        start: first.start as u32,
                        end: last.end as u32,
                    })?;
                    let mut block = OutlineNode::new(
                        "code",
                        Some("rust".into()),
                        input.slice(Span {
                            start: r.start as u32,
                            end: r.end as u32,
                        })?,
                    );
                    let provider = OutlineProviderId {
                        flora: "rust".into(),
                        provider: "file".into(),
                    };
                    if let Ok(child) = bloom.outline_source(&provider, &source) {
                        block.embed(child);
                    }
                    root.push(block);
                }
            }
            _ => {}
        }
    }
    Ok(root)
}

/// Experimental selector notation, confined to this demo kind.
pub fn reference(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("outline", "keyword")?;
    let len = p.rest().find(char::is_whitespace).unwrap_or(p.rest().len());
    if len == 0 {
        return Err("Expected workspace path".into());
    }
    let path = p.take(len, "string");
    let mut selector = vec![];
    while !p.rest().is_empty() {
        let kind = p.ident("type")?;
        p.punct("[")?;
        let n = p.rest().find(']').ok_or("Expected ]")?;
        if n == 0 {
            return Err("Expected a label".into());
        }
        let value = p.take(n, "string");
        let label = match value.strip_prefix('#') {
            Some(hash) => OutlineLabel::Hash(hash.into()),
            None => OutlineLabel::Named(vec![value]),
        };
        p.punct("]")?;
        let ordinal = if p.eat("#", "punctuation.delimiter") {
            let n = p.rest().bytes().take_while(u8::is_ascii_digit).count();
            if n == 0 {
                return Err("Expected an ordinal".into());
            }
            Some(
                p.take(n, "number")
                    .parse()
                    .ok()
                    .filter(|n: &u32| *n > 0)
                    .ok_or("Expected a positive ordinal")?,
            )
        } else {
            None
        };
        selector.push(SelectorStep {
            kind,
            label,
            ordinal,
        });
    }
    p.instance.name = Some(path.clone());
    p.instance.extra_properties.push((
        "target".into(),
        Property::Outline(OutlineId { path, selector }),
    ));
    Ok(())
}

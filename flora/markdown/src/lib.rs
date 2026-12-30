//! Markdown sections and fenced examples, with optional Rust suboutlines.
use bloom_flora_sdk::*;
use pulldown_cmark::{CodeBlockKind, Event, Parser as Markdown, Tag, TagEnd};
use std::ops::Range;

export_flora!(Vocabulary {
    name: "markdown",
    providers: &[Provider {
        name: "file",
        extensions: &["md"],
        read: document
    }],
    contexts: vec![],
    kinds: &[],
});

// A heading owns the following blocks until a heading of equal or lower
// rank. Delay slicing its source until that boundary is known.
struct Section {
    level: u8,
    start: usize,
    title: String,
    name_span: Option<Span>,
    children: Vec<OutlineNode>,
    regions: Vec<DeclarationRegion>,
}

fn span(range: Range<usize>) -> Span {
    Span {
        start: range.start as u32,
        end: range.end as u32,
    }
}

fn close_sections(
    input: &Source,
    root: &mut OutlineNode,
    stack: &mut Vec<Section>,
    level: u8,
    end: usize,
) -> Result<(), String> {
    while stack.last().is_some_and(|s| s.level >= level) {
        let section = stack.pop().unwrap();
        let name = (!section.title.is_empty()).then_some(section.title);
        let mut node = OutlineNode::new("heading", name, input.slice(span(section.start..end))?);
        node.name_span = section.name_span;
        node.regions = section.regions;
        for child in section.children {
            node.push(child);
        }
        append(root, stack, node);
    }
    Ok(())
}

fn append(root: &mut OutlineNode, stack: &mut [Section], node: OutlineNode) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node)
    } else {
        root.push(node)
    }
}

fn document(bloom: &BloomContext, input: &Source) -> Result<OutlineNode, String> {
    let mut root = OutlineNode::new("document", None, input.clone());
    let text = input.text();
    let mut stack = vec![];
    let (masked, regions) = directives::extract(&text);
    let mut regions = regions.into_iter().peekable();
    let mut assign = |stack: &mut Vec<Section>, root: &mut OutlineNode, before: usize| {
        while regions
            .peek()
            .is_some_and(|r| (r.ranges[0].start as usize) < before)
        {
            let mut r = regions.next().unwrap();
            if let Some(section) = stack.last_mut() {
                for range in &mut r.ranges {
                    range.start -= section.start as u32;
                    range.end -= section.start as u32;
                }
                if let RegionMode::Selected(selector) = &mut r.mode {
                    selector.start -= section.start as u32;
                    selector.end -= section.start as u32;
                }
                section.regions.push(r);
            } else {
                root.regions.push(r);
            }
        }
    };
    let mut events = Markdown::new(&masked).into_offset_iter();
    // Container blocks can contain examples of entire documents. Their
    // headings must never terminate a section of the enclosing document.
    let mut depth = 0;
    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::Heading { level, .. }) if depth == 0 => {
                assign(&mut stack, &mut root, range.start);
                let level = level as u8;
                close_sections(input, &mut root, &mut stack, level, range.start)?;
                let mut title = String::new();
                let mut extent: Option<Range<usize>> = None;
                for (event, r) in events.by_ref() {
                    match event {
                        Event::End(TagEnd::Heading(_)) => break,
                        Event::Text(s) | Event::Code(s) => title.push_str(&s),
                        Event::SoftBreak | Event::HardBreak => title.push(' '),
                        _ => {}
                    }
                    let bounds = extent.get_or_insert(r.clone());
                    bounds.end = bounds.end.max(r.end);
                }
                stack.push(Section {
                    level,
                    start: range.start,
                    title,
                    name_span: extent.map(|r| span(r.start - range.start..r.end - range.start)),
                    children: vec![],
                    regions: vec![],
                });
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if depth == 0 => {
                let language = info.split_whitespace().next();
                let mut block = OutlineNode::new(
                    "code",
                    language.map(str::to_owned),
                    input.slice(span(range))?,
                );
                let mut body = String::new();
                let mut content: Option<Range<usize>> = None;
                for (event, r) in events.by_ref() {
                    match event {
                        Event::Text(s) => {
                            body.push_str(&s);
                            content.get_or_insert(r.clone()).end = r.end;
                        }
                        Event::End(TagEnd::CodeBlock) => break,
                        _ => {}
                    }
                }
                // A source slice preserves original offsets. A de-indented
                // body may require a discontinuous mapping, so keep it local.
                if language == Some("rust")
                    && let Some(r) = content
                    && text[r.clone()].replace("\r\n", "\n") == body
                {
                    let source = input.slice(span(r))?;
                    let provider = OutlineProviderId {
                        flora: "rust".into(),
                        provider: "file".into(),
                    };
                    if let Ok(child) = bloom.outline_source(&provider, &source) {
                        block.embed(child);
                    }
                }
                append(&mut root, &mut stack, block);
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    assign(&mut stack, &mut root, usize::MAX);
    close_sections(input, &mut root, &mut stack, 0, text.len())?;
    Ok(root)
}

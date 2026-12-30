use bloom_flora_sdk::*;
use bloom_outline::Language;

pub fn rust_file(_: &BloomContext, input: &Source) -> Result<OutlineNode, String> {
    let file = bloom_outline::outline::<bloom_outline::Rust>(&input.text())?;
    convert(input, file)
}

fn convert(input: &Source, item: bloom_outline::Item) -> Result<OutlineNode, String> {
    let mut node = OutlineNode::new(
        item.kind,
        None,
        input.slice(Span {
            start: item.range.start as u32,
            end: item.range.end as u32,
        })?,
    );
    let relative = |range: std::ops::Range<usize>| Span {
        start: (range.start - item.range.start) as u32,
        end: (range.end - item.range.start) as u32,
    };
    node.name = item.name;
    node.name_span = item.name_span.map(relative);
    node.attachments = item
        .attachments
        .into_iter()
        .map(|a| Attachment {
            kind: if a.annotation {
                AttachmentKind::Annotation
            } else {
                AttachmentKind::Comment
            },
            range: relative(a.range),
        })
        .collect();
    node.diagnostics = item
        .diagnostics
        .into_iter()
        .map(|(range, message)| Diagnostic {
            level: Severity::Error,
            range: relative(range),
            message,
        })
        .collect();
    node.fingerprints = Some(OutlineFingerprints {
        scheme: bloom_outline::Rust::SCHEME.into(),
        own: item.own,
        structural: item.structural,
    });
    for child in item.children {
        node.push(convert(input, child)?);
    }
    Ok(node)
}

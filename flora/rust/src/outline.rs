use bloom_flora_sdk::*;
use bloom_outline::Language;

pub fn rust_file(_: &BloomContext, input: &Source) -> Result<OutlineNode, String> {
    let text = input.text();
    let file = bloom_outline::outline::<bloom_outline::Rust>(&text)?;
    convert(input, &text, file)
}

fn convert(input: &Source, text: &str, item: bloom_outline::Item) -> Result<OutlineNode, String> {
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
    node.regions = crate::comments::discover(text, &item);
    node.name = item.name;
    node.name_span = item.name_span.map(relative);
    node.attachments = item
        .attachments
        .into_iter()
        .map(|a| Attachment {
            kind: match a.kind {
                bloom_outline::AttachmentKind::Annotation => AttachmentKind::Annotation,
                bloom_outline::AttachmentKind::Comment => AttachmentKind::Comment,
                bloom_outline::AttachmentKind::StandaloneComment => {
                    AttachmentKind::StandaloneComment
                }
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
        node.push(convert(input, text, child)?);
    }
    Ok(node)
}

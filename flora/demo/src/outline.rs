use bloom_flora_sdk::*;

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
    let id = OutlineId { path, selector };
    let properties = &mut p.instance.properties;
    match p.bloom.resolve_outline(&id) {
        Ok(node) => {
            properties.push(("target".into(), Property::Outline(node.id())));
            let content = node.content();
            properties.push(("kind".into(), Property::Text(content.kind())));
            properties.push((
                "content hash".into(),
                Property::Text(content.content_hash()),
            ));
            if let Some(span) = content.name_span() {
                properties.push((
                    "name".into(),
                    Property::Text(content.input().slice(span)?.text()),
                ));
            }
            if let Some(parent) = node.parent() {
                properties.push(("parent".into(), Property::Outline(parent.id())));
            }
            let children = node
                .children()
                .into_iter()
                .map(|child| Property::Outline(child.id()))
                .collect();
            properties.push(("children".into(), Property::List(children)));
        }
        Err(message) => {
            properties.push(("target".into(), Property::Outline(id)));
            properties.push(("lookup error".into(), Property::Text(message)));
        }
    }
    Ok(())
}

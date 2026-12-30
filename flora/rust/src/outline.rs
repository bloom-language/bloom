//! Rust syntax stays in the component. Only slices and outline items escape.
use bloom_sdk::*;
use syn::{Item, spanned::Spanned};

pub fn rust_file(_: &BloomContext, input: &Source) -> Result<OutlineNode, String> {
    let text = input.text();
    let file = syn::parse_file(&text).map_err(|e| format!("Invalid Rust: {e}"))?;
    // syn strips a BOM and shebang before tokenization.
    let prefix = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let code = if file.shebang.is_some() {
        &prefix[prefix.find('\n').unwrap_or(prefix.len())..]
    } else {
        prefix
    };
    let source = input.slice(Span {
        start: (text.len() - code.len()) as u32,
        end: text.len() as u32,
    })?;
    let mut root = OutlineNode::new("file", None, input.clone());
    items(&mut root, &source, code, &file.items)?;
    Ok(root)
}

fn slice(input: &Source, item: &impl Spanned) -> Result<Source, String> {
    let r = item.span().byte_range();
    input.slice(Span {
        start: r.start as u32,
        end: r.end as u32,
    })
}
fn items(
    parent: &mut OutlineNode,
    input: &Source,
    text: &str,
    items: &[Item],
) -> Result<(), String> {
    for item in items {
        let (kind, name) = match item {
            Item::Fn(f) => ("fn", f.sig.ident.to_string()),
            Item::Mod(m) => ("mod", m.ident.to_string()),
            Item::Struct(s) => ("struct", s.ident.to_string()),
            Item::Enum(e) => ("enum", e.ident.to_string()),
            Item::Trait(t) => ("trait", t.ident.to_string()),
            Item::Type(t) => ("type", t.ident.to_string()),
            Item::Const(c) => ("const", c.ident.to_string()),
            Item::Static(s) => ("static", s.ident.to_string()),
            Item::Impl(i) => (
                "impl",
                text.get(i.self_ty.span().byte_range())
                    .ok_or("Invalid impl span")?
                    .to_owned(),
            ),
            _ => continue,
        };
        let mut node = OutlineNode::new(kind, Some(name), slice(input, item)?);
        match item {
            Item::Mod(m) => {
                if let Some((_, body)) = &m.content {
                    self::items(&mut node, input, text, body)?
                }
            }
            Item::Struct(s) => {
                for field in &s.fields {
                    node.push(OutlineNode::new(
                        "field",
                        field.ident.as_ref().map(ToString::to_string),
                        slice(input, field)?,
                    ));
                }
            }
            Item::Enum(e) => {
                for v in &e.variants {
                    node.push(OutlineNode::new(
                        "variant",
                        Some(v.ident.to_string()),
                        slice(input, v)?,
                    ));
                }
            }
            Item::Impl(i) => {
                for member in &i.items {
                    if let syn::ImplItem::Fn(f) = member {
                        node.push(OutlineNode::new(
                            "fn",
                            Some(f.sig.ident.to_string()),
                            slice(input, f)?,
                        ));
                    }
                }
            }
            Item::Trait(t) => {
                for member in &t.items {
                    if let syn::TraitItem::Fn(f) = member {
                        node.push(OutlineNode::new(
                            "fn",
                            Some(f.sig.ident.to_string()),
                            slice(input, f)?,
                        ));
                    }
                }
            }
            _ => {}
        }
        parent.push(node);
    }
    Ok(())
}

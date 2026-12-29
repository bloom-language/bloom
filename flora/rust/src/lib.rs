use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "rust",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "function",
            supports: &[("core", "top-level")],
            parse: function,
            grammar: Some(include_str!("function.json"))
        },
        Definition {
            name: "struct",
            supports: &[("core", "top-level")],
            parse: structure,
            grammar: Some(include_str!("struct.json"))
        },
    ],
});
fn function(p: &mut Parser<'_>) -> Result<(), String> {
    let public = p.eat("pub", "keyword");
    p.require("fn", "keyword")?;
    let name = p.ident("function")?;
    p.instance.name = Some(name.clone());
    p.instance.properties = json!({"name":name,"public":public,"parameters":[]});
    p.punct("(")?;
    if !p.eat(")", "punctuation.bracket") {
        loop {
            let param = p.ident("variable.parameter")?;
            p.require(":", "punctuation.delimiter")?;
            let ty = p.ident("type")?;
            p.instance.properties["parameters"]
                .as_array_mut()
                .unwrap()
                .push(json!({"name":param,"type":ty}));
            if !p.eat(",", "punctuation.delimiter") {
                break;
            }
        }
        p.punct(")")?;
    }
    if p.eat("->", "operator") {
        p.instance.properties["return_type"] = json!(p.ident("type")?);
    }
    let mut buds = vec![];
    let body = p.body("core.code")?;
    p.instance.extra_properties.push((
        "body".into(),
        Property::List(
            body.iter()
                .map(|d| Property::Declaration(d.clone()))
                .collect(),
        ),
    ));
    for child in body {
        let Some(kind) = child.kind() else { continue };
        if kind.flora == "core" && kind.kind == ["intent"] {
            continue;
        }
        let entry = p
            .bloom
            .ids()
            .lookup(&child.identity())
            .ok_or("Unknown child")?;
        if entry.parent.as_ref() != Some(&p.instance.identity) {
            return Err("Wrong enclosing item".into());
        }
        p.instance.contents.push_str(&format!(
            "\n\n{}.{}: {}",
            kind.flora,
            kind.kind.join("."),
            child.contents()?
        ));
        buds.push(child);
    }
    p.instance.children = buds.into();
    p.punct("}")
}

fn structure(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("struct", "keyword")?;
    p.instance.name = Some(p.ident("type")?);
    p.instance.properties = json!({"name":p.instance.name,"fields":[]});
    p.punct("{")?;
    while !p.eat("}", "punctuation.bracket") {
        let name = p.ident("property")?;
        p.require(":", "punctuation.delimiter")?;
        let ty = p.ident("type")?;
        p.instance.properties["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":name,"type":ty}));
        p.require(",", "punctuation.delimiter")?;
    }
    Ok(())
}

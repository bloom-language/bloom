use bloom_flora_sdk::*;

export_flora!(Vocabulary {
    name: "rust",
    providers: &[Provider {
        name: "file",
        extensions: &["rs"],
        read: outline::rust_file
    }],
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
    p.instance.properties = vec![
        ("name".into(), Property::Text(name)),
        ("public".into(), Property::Bool(public)),
    ];
    p.list_property("parameters", |p, parameters| {
        p.punct("(")?;
        if !p.eat(")", "punctuation.bracket") {
            loop {
                let param = p.ident("variable.parameter")?;
                p.require(":", "punctuation.delimiter")?;
                let ty = p.ident("type")?;
                parameters.push(Property::Object(vec![
                    ("name".into(), Property::Text(param)),
                    ("type".into(), Property::Text(ty)),
                ]));
                if !p.eat(",", "punctuation.delimiter") {
                    break;
                }
            }
            p.punct(")")?;
        }
        Ok(())
    })?;
    if p.eat("->", "operator") {
        let ty = p.ident("type")?;
        p.instance
            .properties
            .push(("return_type".into(), Property::Text(ty)));
    }
    let mut buds = vec![];
    let body = p.body("core.code")?;
    p.instance.properties.push((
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
    let name = p.ident("type")?;
    p.instance.name = Some(name.clone());
    p.instance.properties = vec![("name".into(), Property::Text(name))];
    p.list_property("fields", |p, fields| {
        p.punct("{")?;
        while !p.eat("}", "punctuation.bracket") {
            let name = p.ident("property")?;
            p.require(":", "punctuation.delimiter")?;
            let ty = p.ident("type")?;
            fields.push(Property::Object(vec![
                ("name".into(), Property::Text(name)),
                ("type".into(), Property::Text(ty)),
            ]));
            p.require(",", "punctuation.delimiter")?;
        }
        Ok(())
    })
}

mod comments;
mod outline;

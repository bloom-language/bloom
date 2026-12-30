use bloom_flora_sdk::*;

export_flora!(Vocabulary {
    name: "core",
    providers: &[],
    contexts: vec![
        Context {
            name: "requirement-body".into(),
            options: vec![]
        },
        Context {
            name: "top-level".into(),
            options: vec![]
        },
        Context {
            name: "code".into(),
            options: vec![]
        }
    ],
    kinds: &[
        Definition {
            name: "spec-requirement",
            supports: &[("core", "top-level")],
            parse: requirement,
            grammar: Some(include_str!("requirement.json")),
        },
        Definition {
            name: "intent",
            supports: &[("core", "code"), ("core", "requirement-body")],
            grammar: None,
            parse: intent,
        }
    ],
});
fn intent(p: &mut Parser<'_>) -> Result<(), String> {
    let n = p.rest().bytes().take_while(|&b| b == 39).count();
    if n < 2 {
        return Err("Expected quoted intent".into());
    }
    let quote = p.take(n, "punctuation.delimiter");
    let Some(end) = p.rest().find(&quote) else {
        return Err("Unclosed intent".into());
    };
    let start = p.offset();
    let body = &p.text[start..start + end];
    let body = if n > 2 { body.trim() } else { body }.to_string();
    if end > 0 {
        p.take(end, "string");
    }
    p.require(&quote, "punctuation.delimiter")?;
    p.instance.properties = vec![("text".into(), Property::Text(body.clone()))];
    p.instance.contents = body;
    Ok(())
}

fn requirement(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("req", "keyword")?;
    let name = p.ident("type")?;
    p.instance.name = Some(name.clone());
    let mut intents = vec![];
    let mut buds = vec![];
    for child in p.body("core.requirement-body")? {
        if child
            .kind()
            .is_some_and(|k| k.flora == "core" && k.kind == ["intent"])
        {
            intents.push(child.contents()?);
        } else {
            buds.push(child);
        }
    }
    p.instance.contents = intents.join("\n\n");
    p.instance.properties = vec![
        ("name".into(), Property::Text(name)),
        (
            "intents".into(),
            Property::List(intents.iter().cloned().map(Property::Text).collect()),
        ),
    ];
    p.instance.children = buds.into();
    p.punct("}")?;
    if intents.is_empty() {
        return Err("Missing requirement intent".into());
    }
    Ok(())
}

use bloom_flora_sdk::*;

export_flora!(Vocabulary {
    name: "mermaid",
    providers: &[],
    contexts: vec![],
    kinds: &[
        Definition {
            name: "flowchart",
            supports: &[("core", "code"), ("core", "top-level")],
            parse: flowchart,
            grammar: Some(include_str!("flowchart.json"))
        },
        Definition {
            name: "sequence-diagram",
            supports: &[("core", "top-level")],
            parse: sequence,
            grammar: Some(include_str!("sequence.json"))
        },
    ],
});
fn node(p: &mut Parser<'_>) -> Result<String, String> {
    let id = p.ident("variable")?;
    if p.eat("[", "punctuation.bracket") {
        let end = p.rest().find(']').ok_or("Expected ]")?;
        if end == 0 {
            return Err("Expected label".into());
        }
        p.take(end, "string");
        p.punct("]")?;
    }
    Ok(id)
}

fn flowchart(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("flowchart", "keyword")?;
    p.list_property("edges", |p, edges| {
        p.instance.contents.clear();
        p.punct("{")?;
        while !p.eat("}", "punctuation.bracket") {
            let start = p.offset();
            let from = node(p)?;
            let mut edge = vec![("from".into(), Property::Text(from))];
            let result = (|| {
                let arrow = if p.eat("-->", "operator") {
                    "-->"
                } else {
                    p.require("---", "operator")?;
                    "---"
                };

                edge.push(("arrow".into(), Property::Text(arrow.into())));
                edge.push(("to".into(), Property::Text(node(p)?)));
                Ok::<_, String>(())
            })();
            edges.push(Property::Object(edge));
            result?;
            statement(p, start);
        }
        Ok(())
    })
}

fn sequence(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("sequenceDiagram", "keyword")?;
    p.list_property("messages", |p, messages| {
        p.instance.contents.clear();
        p.punct("{")?;
        while !p.eat("}", "punctuation.bracket") {
            let start = p.offset();
            let from = p.ident("variable")?;
            if !p.eat("->>", "operator") {
                p.require("-->>", "operator")?;
            }
            let to = p.ident("variable")?;
            p.require(":", "punctuation.delimiter")?;
            let end = p.rest().find(['}', '\n']).unwrap_or(p.rest().len());
            if end == 0 {
                return Err("Expected message".into());
            }
            let text = p.take(end, "string");
            messages.push(Property::Object(vec![
                ("from".into(), Property::Text(from)),
                ("to".into(), Property::Text(to)),
                ("text".into(), Property::Text(text.trim().into())),
            ]));
            statement(p, start);
        }
        Ok(())
    })
}

fn statement(p: &mut Parser<'_>, start: usize) {
    if !p.instance.contents.is_empty() {
        p.instance.contents.push('\n');
    }
    p.instance
        .contents
        .push_str(p.text[start..p.offset()].trim_end());
}

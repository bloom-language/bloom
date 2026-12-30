use bloom_sdk::*;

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
    p.instance.properties = json!({"edges":[]});
    p.instance.contents.clear();
    p.punct("{")?;
    while !p.eat("}", "punctuation.bracket") {
        let start = p.offset();
        let from = node(p)?;
        let edge = json!({"from":from});
        let edges = p.instance.properties["edges"].as_array_mut().unwrap();
        let index = edges.len();
        edges.push(edge);
        let arrow = if p.eat("-->", "operator") {
            "-->"
        } else {
            p.require("---", "operator")?;
            "---"
        };
        p.instance.properties["edges"][index]["arrow"] = json!(arrow);
        let to = node(p)?;
        p.instance.properties["edges"][index]["to"] = json!(to);
        statement(p, start);
    }
    Ok(())
}

fn sequence(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("sequenceDiagram", "keyword")?;
    p.instance.properties = json!({"messages":[]});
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
        p.instance.properties["messages"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from":from,"to":to,"text":text.trim()}));
        statement(p, start);
    }
    Ok(())
}

fn statement(p: &mut Parser<'_>, start: usize) {
    if !p.instance.contents.is_empty() {
        p.instance.contents.push('\n');
    }
    p.instance
        .contents
        .push_str(p.text[start..p.offset()].trim_end());
}

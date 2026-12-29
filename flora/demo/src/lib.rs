//! Opt-in fixtures for ambiguous paragraphs and lazy expansion.
use bloom_sdk::*;

export_flora!(Vocabulary {
    name: "demo",
    contexts: vec![],
    kinds: &[
        Definition {
            name: "functions",
            supports: &[("core", "top-level")],
            parse: functions,
            grammar: Some(include_str!(concat!(env!("OUT_DIR"), "/functions.json")))
        },
        Definition {
            name: "chart",
            supports: &[("core", "code"), ("core", "top-level")],
            parse: chart,
            grammar: Some(include_str!("chart.json"))
        },
    ]
});
fn chart(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("flowchart", "keyword")?;
    p.punct("{")?;
    p.require("start", "variable")?;
    p.require("-->", "operator")?;
    p.require("finish", "variable")?;
    p.punct("}")
}

fn functions(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("functions", "keyword")?;
    let mut names = vec![p.ident("function")?];
    while p.eat(",", "punctuation.delimiter") {
        names.push(p.ident("function")?);
    }
    let charts = p.eat("with charts", "keyword");
    p.instance.properties = json!({"functions":names,"charts":charts});
    p.instance.children = Buds::lazy(move |bloom| {
        let target = VocabularyKind::qualified("rust.function")?;
        Ok(names
            .iter()
            .map(|name| {
                let text = if charts {
                    format!("fn {name}() {{\n    flowchart {{ a --> b }}\n}}")
                } else {
                    format!("fn {name}() {{}}")
                };
                bloom.parse_declaration(&target, &bloom.generated_source(&text))
            })
            .collect())
    });
    Ok(())
}

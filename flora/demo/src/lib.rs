//! Opt-in fixtures for ambiguous paragraphs and lazy expansion.
use bloom_flora_sdk::*;

export_flora!(Vocabulary {
    name: "demo",
    providers: &[Provider {
        name: "markdown",
        extensions: &["md"],
        read: outline::markdown
    }],
    contexts: vec![],
    kinds: &[
        Definition {
            name: "outline",
            supports: &[("core", "top-level")],
            parse: outline::reference,
            grammar: None
        },
        Definition {
            name: "bundle",
            supports: &[("core", "top-level")],
            parse: bundle,
            grammar: None,
        },
        Definition {
            name: "item",
            supports: &[],
            parse: item,
            grammar: None,
        },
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
    p.instance.properties = vec![
        (
            "functions".into(),
            Property::List(names.iter().cloned().map(Property::Text).collect()),
        ),
        ("charts".into(), Property::Bool(charts)),
    ];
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
                Child::Wrapped(bloom.parse_declaration(&target, &bloom.generated_source(&text)))
            })
            .collect())
    });
    Ok(())
}

// A single name illustrates three independent local occurrences and one
// existing handle shared between a property and a bud.
fn bundle(p: &mut Parser<'_>) -> Result<(), String> {
    p.require("bundle", "keyword")?;
    let start = p.offset();
    let name = p.ident("variable")?;
    let span = Span {
        start: start as u32,
        end: (start + name.len()) as u32,
    };
    p.instance.syntax.pop();
    let mut identifier = Instance::new("item", p.input.slice(span)?, name.clone());
    identifier.name = Some(name.clone());
    identifier.syntax.push(SyntaxElement::Token(TokenHighlight {
        range: Span {
            start: 0,
            end: name.len() as u32,
        },
        capture: "variable".into(),
    }));
    p.instance
        .syntax
        .push(SyntaxElement::Embedded(identifier.local()));
    let local = |role: &str| {
        let mut d = Instance::new("item", p.bloom.generated_source(&name), name.clone());
        d.name = Some(name.clone());
        d.properties = vec![("role".into(), Property::Text(role.into()))];
        d
    };
    let group = p.bloom.parse_declaration(
        &VocabularyKind::qualified("demo.functions")?,
        &p.bloom.generated_source(&format!("functions {name}")),
    );
    // Reach the same grandchild through two host calls and through the
    // group's own buds. This also exercises memoization across the WIT boundary.
    for key in ["first", "again"] {
        let function = group.buds()?.pop().ok_or("Expected a generated function")?;
        p.instance
            .properties
            .push((key.into(), Property::Declaration(function)));
    }
    p.instance.properties.push((
        "members".into(),
        Property::List(vec![
            Property::Local(local("preview")),
            Property::Declaration(group.clone()),
        ]),
    ));
    p.instance.children = Buds::mixed(vec![local("summary").local(), Child::Wrapped(group)]);
    Ok(())
}

fn item(p: &mut Parser<'_>) -> Result<(), String> {
    p.instance.name = Some(p.ident("variable")?);
    Ok(())
}

mod outline;

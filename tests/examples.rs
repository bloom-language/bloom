mod support;
use anyhow::Result;
use bloom_cli_sdk::{Element, Property, SourceId};
use expect_test::expect;
use support::BloomFixture;

const PARSE: [&str; 3] = ["parse", "rust.function", "src/lib.rs"];

#[test]
fn local_and_wrapped_children_share_one_inspection_graph() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("bundle.bloom", "bundle load")
        .run(["parse", "demo.bundle", "bundle.bloom"])?
        .expect_success()
        .parse()?;
    let [bundle, summary, group, function] = result.declarations.as_slice() else {
        panic!("Expected a summary and a group containing one generated function");
    };
    assert_eq!(summary.properties["role"].as_str(), Some("summary"));
    assert_eq!(group.kind, "demo.functions");
    assert_eq!(function.kind, "rust.function");
    assert_eq!(function.parent, Some(group.identity));
    let props = &bundle.properties;
    assert_eq!(
        props["members"].as_list().unwrap()[1]
            .as_declaration()
            .unwrap(),
        group.identity
    );
    assert_eq!(props["first"].as_declaration().unwrap(), function.identity);
    assert_eq!(props["first"], props["again"]);
    let records = &result.records;
    assert_eq!(records.len(), 6);
    let preview = result
        .record(
            props["members"].as_list().unwrap()[0]
                .as_declaration()
                .unwrap(),
        )
        .unwrap();
    let token = result.record(bundle.syntax[1].embedded().unwrap()).unwrap();
    assert_eq!(preview.properties["role"].as_str(), Some("preview"));
    assert_eq!(token.start, 7);
    assert_eq!(token.end, 11);
    assert_eq!(token.syntax[0].capture(), Some("variable"));
    assert_ne!(summary.identity, preview.identity);
    assert_ne!(token.identity, summary.identity);
    assert_ne!(token.identity, preview.identity);
    Ok(())
}

#[test]
fn embedded_mermaid() -> Result<()> {
    BloomFixture::new()
        .flora(["core", "rust", "mermaid"])
        .file(
            "src/lib.rs",
            r#"
            fn load() {
                flowchart { start --> finish }
            }
        "#,
        )
        .run(PARSE)?
        .expect_success()
        .expect_stderr(expect![""])
        .expect_declarations(expect![[r#"
            rust.function load
                mermaid.flowchart
                    | start --> finish
        "#]])
        .expect_parses(expect![[r#"
            rust.function 0..49
                mermaid.flowchart 16..46
        "#]]);
    Ok(())
}

#[test]
fn resolve_ambiguity_by_editing_the_file() -> Result<()> {
    let workspace = BloomFixture::new()
        .flora(["core", "rust", "mermaid", "demo"])
        .file(
            "src/lib.rs",
            r#"
            fn load() {
                flowchart { start --> finish }
            }
        "#,
        )
        .build()?;
    let result = workspace
        .run(PARSE)?
        .expect_failure()
        .expect_declarations(expect![[r#"
            rust.function load
                | fn load() {
                |     flowchart { start --> finish }
                | }
        "#]])
        .expect_stderr(expect![""])
        .parse()?;
    expect![[r#"
        [
          {
            "start": 16,
            "end": 46,
            "message": "Ambiguous paragraph in #core.code: demo.chart, mermaid.flowchart",
            "level": "error",
            "candidates": [
              "demo.chart",
              "mermaid.flowchart"
            ]
          }
        ]"#]]
    .assert_eq(&serde_json::to_string_pretty(&result.diagnostics)?);
    workspace.write(
        "src/lib.rs",
        r#"
        fn load() {
            :::{bloom} mermaid.flowchart
            flowchart { start --> finish }
            :::
        }
    "#,
    )?;
    let result = workspace
        .run(PARSE)?
        .expect_success()
        .expect_declarations(expect![[r#"
            rust.function load
                mermaid.flowchart
                    | start --> finish
        "#]])
        .parse()?;
    assert!(result.diagnostics.is_empty());
    Ok(())
}

#[test]
fn identical_generated_siblings_have_distinct_host_identities() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["core", "rust", "demo"])
        .file("example.bloom", "functions load, load")
        .run(["parse", "demo.functions", "example.bloom"])?
        .expect_success()
        .parse()?;
    let declarations = &result.declarations;
    let [group, first, second] = declarations.as_slice() else {
        panic!("Expected two generated functions: {declarations:?}");
    };
    assert!(group.parent.is_none());
    for child in [first, second] {
        assert_eq!(child.name.as_deref(), Some("load"));
        assert_eq!(child.parent, Some(group.identity));
        assert_ne!(child.identity, group.identity);
    }
    assert_ne!(first.identity, second.identity);
    assert_eq!(group.buds, [first.identity, second.identity]);
    Ok(())
}

#[test]
fn one_declaration_can_generate_many_siblings() -> Result<()> {
    let names = (0..100).map(|i| format!("f{i}")).collect::<Vec<_>>();
    let source = format!("functions {}", names.join(", "));
    let result = BloomFixture::new()
        .flora(["rust", "demo"])
        .file("example.bloom", &source)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let records = &result.declarations;
    assert_eq!(records.len(), names.len() + 1);
    for (child, name) in records[1..].iter().zip(names) {
        assert_eq!(child.name.as_ref(), Some(&name));
        assert_eq!(child.parent, Some(records[0].identity));
    }
    Ok(())
}

#[test]
fn generated_children_share_their_source() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["core", "rust", "mermaid", "demo"])
        .file("example.bloom", "functions nested with charts")
        .run(["parse", "demo.functions", "example.bloom"])?
        .expect_success()
        .expect_declarations(expect![[r#"
            demo.functions
                rust.function nested
                    mermaid.flowchart
                        | a --> b
        "#]])
        .parse()?;
    let function = &result.declarations[1];
    let chart = &result.declarations[2];
    assert_eq!(
        chart.generated.as_ref().unwrap().source,
        "flowchart { a --> b }"
    );
    assert!(function.generated.is_some());
    assert_eq!(
        function.generated.as_ref().unwrap().source_id,
        chart.generated.as_ref().unwrap().source_id
    );
    assert_eq!(chart.parent, Some(function.identity));
    Ok(())
}

#[test]
fn cli_reports_missing_port() -> Result<()> {
    BloomFixture::new()
        .run(["serve", "--port"])?
        .expect_failure()
        .expect_stdout(expect![""])
        .expect_stderr(expect!["Error: missing port\n"]);
    Ok(())
}

#[test]
fn missing_expansion_target_is_a_generated_error_declaration() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["core", "demo"])
        .file("example.bloom", "functions load")
        .run(["parse", "demo.functions", "example.bloom"])?
        .expect_failure()
        .expect_declarations(expect![[r#"
            demo.functions
                error
        "#]])
        .parse()?;
    assert!(!result.valid);
    assert_eq!(result.diagnostics[0].message, "Unknown kind: rust.function");
    assert_eq!(result.diagnostics[0].generated, Some(SourceId(1)));
    Ok(())
}

#[test]
fn sibling_paragraphs_follow_source_order() -> Result<()> {
    BloomFixture::new()
        .flora(["core", "rust", "mermaid"])
        .file(
            "src/lib.rs",
            r#"
            fn load() {
                flowchart { a --> b }

                flowchart { b --> c }
            }
        "#,
        )
        .run(PARSE)?
        .expect_success()
        .expect_declarations(expect![[r#"
            rust.function load
                mermaid.flowchart
                    | a --> b
                mermaid.flowchart
                    | b --> c
        "#]])
        .expect_parses(expect![[r#"
            rust.function 0..67
                mermaid.flowchart 16..37
                mermaid.flowchart 43..64
        "#]]);
    Ok(())
}

#[test]
fn flora_selector_resolves_an_ambiguous_paragraph() -> Result<()> {
    BloomFixture::new()
        .flora(["core", "rust", "mermaid", "demo"])
        .file(
            "src/lib.rs",
            r#"
            fn load() {
                :::{bloom} mermaid
                flowchart { start --> finish }
                :::
            }
        "#,
        )
        .run(PARSE)?
        .expect_success()
        .expect_declarations(expect![[r#"
            rust.function load
                mermaid.flowchart
                    | start --> finish
        "#]]);
    Ok(())
}

#[test]
fn flora_selector_cannot_load_an_unavailable_flora() -> Result<()> {
    // Demo could parse the same body. The selector must prevent that fallback.
    let result = BloomFixture::new()
        .flora(["core", "rust", "demo"])
        .file(
            "src/lib.rs",
            r#"
            fn load() {
                :::{bloom} mermaid
                flowchart { start --> finish }
                :::
            }
        "#,
        )
        .run(PARSE)?
        .expect_failure()
        .expect_declarations(expect![[r#"
            rust.function load
                | fn load() {
                |     :::{bloom} mermaid
                |     flowchart { start --> finish }
                |     :::
                | }
        "#]])
        .parse()?;
    assert_eq!(result.diagnostics[0].message, "Unknown flora: mermaid");
    Ok(())
}

#[path = "examples/workspace.rs"]
mod workspace;

#[test]
fn function_properties_reference_the_same_declarations_as_syntax_and_buds() -> Result<()> {
    let source = "pub fn load(path: Path, retries: u32) -> Config {
  ''Read it.''

  flowchart { start --> done }
}";
    let result = BloomFixture::new()
        .flora(["rust", "mermaid"])
        .file("src/lib.rs", source)
        .run(PARSE)?
        .expect_success()
        .parse()?;
    let function = &result.declarations[0];
    let body = function.properties["body"].as_list().unwrap();
    let embedded = function
        .syntax
        .iter()
        .filter_map(Element::embedded)
        .collect::<Vec<_>>();
    let props = &function.properties;
    assert_eq!(
        props.keys().map(String::as_str).collect::<Vec<_>>(),
        ["name", "public", "parameters", "return_type", "body"]
    );
    assert_eq!(props["name"].as_str(), Some("load"));
    assert_eq!(props["public"], Property::Bool(true));
    assert_eq!(props["return_type"].as_str(), Some("Config"));
    let parameters = props["parameters"].as_list().unwrap();
    assert_eq!(parameters.len(), 2);
    for (param, (name, ty)) in parameters
        .iter()
        .zip([("path", "Path"), ("retries", "u32")])
    {
        let fields = param.as_object().unwrap();
        assert_eq!(fields["name"].as_str(), Some(name));
        assert_eq!(fields["type"].as_str(), Some(ty));
    }
    assert_eq!(
        body.iter()
            .map(|p| p.as_declaration().unwrap())
            .collect::<Vec<_>>(),
        embedded
    );
    assert_eq!(function.buds, [body[1].as_declaration().unwrap()]);
    assert_eq!(result.records.len(), 3);
    for (index, kind) in ["core.intent", "mermaid.flowchart"].iter().enumerate() {
        let target = result
            .record(body[index].as_declaration().unwrap())
            .unwrap();
        assert_eq!(target.kind, *kind);
    }
    Ok(())
}

#[test]
fn syntax_retains_errors_and_intents_independently_of_buds() -> Result<()> {
    let source = "fn load() {\n  ''🌿''\n\n  nonsense\n\n  flowchart { a --> }\n\n  flowchart { b --> c }\n}";
    let result = BloomFixture::new()
        .flora(["rust", "mermaid"])
        .file("src/lib.rs", source)
        .run(PARSE)?
        .expect_failure()
        .expect_parses(expect![[r#"
            rust.function 0..84
                core.intent 14..22
                error 26..34
                mermaid.flowchart 38..57
                mermaid.flowchart 61..82
        "#]])
        .parse()?;
    let records = &result.records;
    let function = &records[0];
    assert!(!function.partial);
    assert!(function.diagnostics.is_empty());
    assert_eq!(result.diagnostics.len(), 2);
    assert_eq!(function.buds.len(), 2);
    let chart = &result.declarations[1];
    assert!(chart.partial);
    assert_eq!(
        chart.properties["edges"].as_list().unwrap()[0]
            .as_object()
            .unwrap()["from"]
            .as_str(),
        Some("a")
    );
    assert_eq!(
        chart.identity,
        function
            .syntax
            .iter()
            .filter_map(Element::embedded)
            .nth(2)
            .unwrap()
    );
    assert!(!result.declarations[2].partial);
    Ok(())
}

#[test]
fn complete_parse_wins_and_multiple_partial_readings_are_inspectable() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["mermaid", "demo"])
        .file(
            "chart.bloom",
            "flowchart { a --> b }\n\nflowchart { start --> }",
        )
        .run(["inspect"])?
        .expect_failure()
        .workspace()?;
    let roots = &result.roots;
    assert!(roots[0].parse.valid);
    assert_eq!(roots[0].parse.records.len(), 1);
    let records = &roots[1].parse.records;
    assert_eq!(records[0].kind, "error");
    assert_eq!(
        records[0].alternatives,
        [records[1].identity, records[2].identity]
    );
    assert_eq!(
        result.diagnostics[0].diagnostic.candidates,
        ["demo.chart", "mermaid.flowchart"]
    );
    assert!(
        records[1..]
            .iter()
            .all(|d| d.partial && !d.diagnostics[0].message.is_empty())
    );
    Ok(())
}

#[path = "examples/outlines.rs"]
mod outlines;

#[path = "examples/markdown.rs"]
mod markdown;

#[path = "examples/rust_comments.rs"]
mod rust_comments;

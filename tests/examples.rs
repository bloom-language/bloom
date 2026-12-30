mod support;
use anyhow::Result;
use expect_test::expect;
use serde_json::json;
use support::BloomFixture;

const PARSE: [&str; 3] = ["parse", "rust.function", "src/lib.rs"];

#[test]
fn local_and_wrapped_children_share_one_inspection_graph() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("bundle.bloom", "bundle load")
        .run(["parse", "demo.bundle", "bundle.bloom"])?
        .expect_success()
        .json()?;
    let [bundle, summary, group, function] = result["declarations"].as_array().unwrap().as_slice()
    else {
        panic!("Expected a summary and a group containing one generated function");
    };
    assert_eq!(summary["properties"]["role"], "summary");
    assert_eq!(group["kind"], "demo.functions");
    assert_eq!(function["kind"], "rust.function");
    assert_eq!(function["parent"], group["identity"]);
    let props = &bundle["properties"];
    assert_eq!(props["members"][1]["$declaration"], group["identity"]);
    assert_eq!(props["first"]["$declaration"], function["identity"]);
    assert_eq!(props["first"], props["again"]);
    let records = result["records"].as_array().unwrap();
    assert_eq!(records.len(), 6);
    let preview = records
        .iter()
        .find(|r| r["identity"] == props["members"][0]["$declaration"])
        .unwrap();
    let token = records
        .iter()
        .find(|r| r["identity"] == bundle["syntax"][1]["embedded"])
        .unwrap();
    assert_eq!(preview["properties"]["role"], "preview");
    assert_eq!(token["start"], 7);
    assert_eq!(token["end"], 11);
    assert_eq!(token["syntax"][0]["capture"], "variable");
    assert_ne!(summary["identity"], preview["identity"]);
    assert_ne!(token["identity"], summary["identity"]);
    assert_ne!(token["identity"], preview["identity"]);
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
        .json()?;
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
    .assert_eq(&serde_json::to_string_pretty(&result["diagnostics"])?);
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
        .json()?;
    assert_eq!(result["diagnostics"], json!([]));
    Ok(())
}

#[test]
fn identical_generated_siblings_have_distinct_host_identities() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["core", "rust", "demo"])
        .file("example.bloom", "functions load, load")
        .run(["parse", "demo.functions", "example.bloom"])?
        .expect_success()
        .json()?;
    let declarations = result["declarations"].as_array().unwrap();
    let [group, first, second] = declarations.as_slice() else {
        panic!("Expected two generated functions: {declarations:?}");
    };
    assert!(group["parent"].is_null());
    for child in [first, second] {
        assert_eq!(child["name"], "load");
        assert_eq!(child["parent"], group["identity"]);
        assert_ne!(child["identity"], group["identity"]);
    }
    assert_ne!(first["identity"], second["identity"]);
    assert_eq!(
        group["buds"],
        json!([first["identity"], second["identity"]])
    );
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
        .json()?;
    let records = result["declarations"].as_array().unwrap();
    assert_eq!(records.len(), names.len() + 1);
    for (child, name) in records[1..].iter().zip(names) {
        assert_eq!(child["name"], name);
        assert_eq!(child["parent"], records[0]["identity"]);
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
        .json()?;
    let function = &result["declarations"][1];
    let chart = &result["declarations"][2];
    assert_eq!(chart["generated"]["source"], "flowchart { a --> b }");
    assert!(function["generated"]["source_id"].is_number());
    assert_eq!(
        function["generated"]["source_id"],
        chart["generated"]["source_id"]
    );
    assert_eq!(chart["parent"], function["identity"]);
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
        .json()?;
    assert_eq!(result["valid"], false);
    assert_eq!(
        result["diagnostics"][0]["message"],
        "Unknown kind: rust.function"
    );
    assert_eq!(result["diagnostics"][0]["generated"], 1);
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
        .json()?;
    assert_eq!(
        result["diagnostics"][0]["message"],
        "Unknown flora: mermaid"
    );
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
        .json()?;
    let function = &result["declarations"][0];
    let body = &function["properties"]["body"];
    let embedded = function["syntax"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s.get("embedded"))
        .collect::<Vec<_>>();
    assert_eq!(
        function["properties"],
        json!({
            "name":"load", "public":true, "return_type":"Config",
            "parameters":[{"name":"path","type":"Path"},{"name":"retries","type":"u32"}],
            "body":[{"$declaration":embedded[0]}, {"$declaration":embedded[1]}]
        })
    );
    assert_eq!(function["buds"], json!([body[1]["$declaration"]]));
    assert_eq!(result["records"].as_array().unwrap().len(), 3);
    for (index, kind) in ["core.intent", "mermaid.flowchart"].iter().enumerate() {
        let target = result["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["identity"] == body[index]["$declaration"])
            .unwrap();
        assert_eq!(target["kind"], *kind);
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
        .json()?;
    let records = result["records"].as_array().unwrap();
    let function = &records[0];
    assert_eq!(function["partial"], false);
    assert_eq!(function["diagnostics"], json!([]));
    assert_eq!(result["diagnostics"].as_array().unwrap().len(), 2);
    assert_eq!(function["buds"].as_array().unwrap().len(), 2);
    let chart = &result["declarations"][1];
    assert_eq!(chart["partial"], true);
    assert_eq!(chart["properties"]["edges"][0]["from"], "a");
    assert_eq!(
        chart["identity"],
        function["syntax"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s.get("embedded"))
            .nth(2)
            .unwrap()
            .clone()
    );
    assert_eq!(result["declarations"][2]["partial"], false);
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
        .json()?;
    let roots = &result["roots"];
    assert_eq!(roots[0]["parse"]["valid"], true);
    assert_eq!(roots[0]["parse"]["records"].as_array().unwrap().len(), 1);
    let records = roots[1]["parse"]["records"].as_array().unwrap();
    assert_eq!(records[0]["kind"], "error");
    assert_eq!(
        records[0]["alternatives"],
        json!([records[1]["identity"], records[2]["identity"]])
    );
    assert_eq!(
        result["diagnostics"][0]["candidates"],
        json!(["demo.chart", "mermaid.flowchart"])
    );
    assert!(
        records[1..]
            .iter()
            .all(|d| d["partial"] == true && d["diagnostics"][0]["message"].is_string())
    );
    Ok(())
}

#[path = "examples/outlines.rs"]
mod outlines;

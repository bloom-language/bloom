mod support;
use anyhow::Result;
use expect_test::expect;
use serde_json::json;
use support::BloomFixture;

const PARSE: [&str; 3] = ["parse", "rust.function", "src/lib.rs"];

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
        .expect_declarations(expect![""])
        .expect_stderr(expect![""])
        .json()?;
    expect![[r#"
        [
          {
            "start": 16,
            "end": 46,
            "message": "Ambiguous paragraph in #core.code: demo.chart, mermaid.flowchart",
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
fn missing_expansion_target_is_a_construction_error() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["core", "demo"])
        .file("example.bloom", "functions load")
        .run(["parse", "demo.functions", "example.bloom"])?
        .expect_failure()
        .expect_declarations(expect![""])
        .json()?;
    assert_eq!(result["valid"], true);
    assert_eq!(result["diagnostics"], json!([]));
    assert!(
        result["construction_error"]
            .as_str()
            .unwrap()
            .contains("Unknown kind")
    );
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
        .expect_declarations(expect![""])
        .json()?;
    assert_eq!(
        result["diagnostics"][0]["message"],
        "Unknown flora: mermaid"
    );
    Ok(())
}

#[path = "examples/workspace.rs"]
mod workspace;

use super::*;

#[test]
fn markdown_directives_belong_to_sections_and_keep_file_offsets() -> Result<()> {
    let source = r#"# Guide 🌿

Rationale.

::::{note}
:::{bloom}
req load {
    ''Load it.''
}

struct Foo {}
:::
::::

## More

````{bloom} rust.struct
struct Bar {}
````
"#
    .replace('\n', "\r\n");
    let project = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file("guide.md", &source)
        .build()?;
    let snapshot = project.run(["inspect"])?.expect_success().workspace()?;
    assert_eq!(
        snapshot
            .roots
            .iter()
            .map(|r| (r.line, r.owner))
            .collect::<Vec<_>>(),
        [(7, Some(1)), (11, Some(1)), (18, Some(2))]
    );
    assert_eq!(snapshot.declarations[0].contents, "Load it.");
    for (root, body) in snapshot.roots.iter().zip([
        "req load {\r\n    ''Load it.''\r\n}",
        "struct Foo {}",
        "struct Bar {}",
    ]) {
        assert_eq!(&source[root.start..root.end], body);
    }
    project.write(
        "guide.md",
        &source
            .replace("Rationale.", "Revised.\r\nMore.")
            .replace("Load it.", "Save it."),
    )?;
    let edited = project.run(["inspect"])?.expect_success().workspace()?;
    assert_eq!(edited.roots[0].line, 8);
    assert_eq!(edited.declarations[0].contents, "Save it.");
    Ok(())
}

#[test]
fn only_selected_sections_accept_adjacent_declarations() -> Result<()> {
    let output = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file(
            "types.md",
            r#"
        :::{bloom}
        struct A {}
        struct B {}
        :::
        :::{bloom} rust
        struct C {}
        struct D {}
        :::
        :::{bloom} rust.struct
        struct E {}
        struct F {}
        nonsense
        :::
    "#,
        )
        .run(["inspect"])?
        .expect_failure()
        .workspace()?;
    assert_eq!(output.diagnostics.len(), 2);
    assert_eq!(
        output.diagnostics[0].diagnostic.message,
        "Unexpected trailing input"
    );
    assert_eq!(output.diagnostics[1].line, 12);
    assert_eq!(
        output
            .declarations
            .iter()
            .map(|d| d.name.as_deref())
            .collect::<Vec<_>>(),
        [Some("A"), Some("C"), Some("D"), Some("E"), Some("F"), None]
    );
    Ok(())
}

#[test]
fn selectors_disambiguate_only_their_own_section() -> Result<()> {
    let source = [" mermaid", " demo.chart", "", " unknown", " mermaid.absent"]
        .map(|s| format!(":::{{bloom}}{s}\nflowchart {{ start --> finish }}\n:::\n"))
        .concat();
    let output = BloomFixture::new()
        .flora(["markdown", "mermaid", "demo"])
        .file("graphs.md", &source)
        .run(["inspect"])?
        .expect_failure()
        .workspace()?;
    assert_eq!(output.diagnostics.len(), 3);
    assert_eq!(output.diagnostics[1].line, 10);
    let invalid = &output.diagnostics[1].diagnostic;
    assert_eq!(&source[invalid.start..invalid.end], "unknown");
    assert_eq!(output.declarations[0].kind, "mermaid.flowchart");
    assert_eq!(output.declarations[1].kind, "demo.chart");
    assert_eq!(
        output.diagnostics[0].diagnostic.candidates,
        ["demo.chart", "mermaid.flowchart"]
    );
    assert_eq!(
        output.diagnostics[1].diagnostic.message,
        "Unknown flora: unknown"
    );
    assert_eq!(
        output.diagnostics[2].diagnostic.message,
        "Unknown declaration kind: mermaid.absent"
    );
    Ok(())
}

#[test]
fn literal_examples_and_links_are_opaque() -> Result<()> {
    let output = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file(
            "examples.md",
            r#"
        ````md
        :::{bloom}
        struct Literal {}
        :::
        ````

        ::::{bloom:link} target
        :::{bloom}
        struct LinkBody {}
        :::
        ::::

            :::{bloom}
            struct Indented {}
            :::

        :::{bloom}
        struct Real {}
        :::
    "#,
        )
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    assert_eq!(output.declarations.len(), 1);
    assert_eq!(output.declarations[0].name.as_deref(), Some("Real"));
    Ok(())
}

#[test]
fn nested_and_unclosed_directives_are_diagnostics() -> Result<()> {
    let output = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file(
            "a.md",
            "::::{bloom}\n:::{bloom} rust\nstruct A {}\n:::\n::::\n",
        )
        .file("b.md", "```{bloom}\nstruct B {}\n:::\n")
        .file("c.md", ":::{bloom}\nstruct C {}\n")
        .run(["inspect"])?
        .expect_failure()
        .workspace()?;
    assert_eq!(output.diagnostics.len(), 3);
    assert_eq!(output.diagnostics[0].line, 2);
    assert!(output.diagnostics[0].diagnostic.message.contains("Nested"));
    for issue in &output.diagnostics[1..] {
        assert_eq!(issue.line, 1);
        assert!(issue.diagnostic.message.contains("closing fence"));
    }
    Ok(())
}

use super::*;

#[test]
fn rust_and_markdown_share_fences_and_selectors() -> Result<()> {
    let mut rust = String::new();
    let mut markdown = String::new();
    for fence in [":::", "```"] {
        for selector in ["", " rust", " rust.struct"] {
            let block = format!("{fence}{{bloom}}{selector}\nstruct Config {{}}\n{fence}\n");
            markdown.push_str(&block);
            for prefix in ["//", "///"] {
                for line in block.lines() {
                    rust.push_str(&format!("{prefix} {line}\n"));
                }
            }
        }
    }
    rust.push_str("fn load() {}\n");
    let snapshot = BloomFixture::new()
        .flora(["rust", "markdown"])
        .file("guide.md", &markdown)
        .file("lib.rs", &rust)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    assert_eq!(snapshot.roots.len(), 18);
    for root in &snapshot.roots {
        let record = &snapshot.declarations[root.first];
        assert_eq!(record.kind, "rust.struct");
        assert_eq!(record.contents, "struct Config {}");
        if root.file == "lib.rs" {
            assert_eq!(root.owner, Some(1));
        }
    }
    Ok(())
}

#[test]
fn mixed_prefixes_preserve_body_and_original_locations() -> Result<()> {
    let project = BloomFixture::new().flora(["rust"]).build()?;
    for newline in ["\n", "\r\n"] {
        let source = r#"mod storage {
    /// 🌿
    // :::{bloom}
    /// req load {
    //     ''Load 🌿.''
    /// }
    //
    // // Bloom comment
    /// struct Broken {
    //     value: ?,
    /// }
    // :::
    fn load() {}
}"#
        .replace('\n', newline);
        project.write("lib.rs", &source)?;
        let snapshot = project.run(["inspect"])?.expect_failure().workspace()?;
        assert_eq!(snapshot.roots.len(), 2);
        let root = &snapshot.roots[0];
        assert_eq!(root.line, 4);
        assert_eq!(root.owner, Some(2));
        assert_eq!(
            root.source(&source)?,
            "req load {\n    ''Load 🌿.''\n}".replace('\n', newline)
        );
        assert_eq!(snapshot.declarations[0].contents, "Load 🌿.");
        assert_eq!(snapshot.diagnostics.len(), 1);
        let issue = &snapshot.diagnostics[0];
        assert_eq!(issue.line, 10);
        assert_eq!(issue.diagnostic.start, source.find('?').unwrap());
        assert_eq!(&source[issue.diagnostic.start..issue.diagnostic.end], "?");
    }
    Ok(())
}

#[test]
fn comment_lookalikes_and_embedded_examples_are_inert() -> Result<()> {
    let source = r##"const A:&str="
// :::{bloom}
// struct String {}
// :::
";
const B:&str=r#"
// :::{bloom}
// struct Raw {}
// :::
"#;
/*
// :::{bloom}
// struct Block {}
// :::
*/
fn f() { // :::{bloom}
    // struct Trailing {}
    // :::
    // :::{bloom}
    // struct Real {}
    // :::
    fn nested() {}
}"##;
    let snapshot = BloomFixture::new()
        .flora(["rust", "markdown"])
        .file("lib.rs", source)
        .file(
            "guide.md",
            "```rust\n// :::{bloom}\n// struct Example {}\n// :::\nfn example() {}\n```",
        )
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    assert_eq!(snapshot.declarations.len(), 1);
    assert_eq!(snapshot.declarations[0].name.as_deref(), Some("Real"));
    Ok(())
}

#[test]
fn interrupted_comment_runs_and_nested_sections_report_the_opener() -> Result<()> {
    let snapshot = BloomFixture::new()
        .flora(["rust"])
        .file("a.rs", "// :::{bloom}\nfn f() {}\n// :::")
        .file("b.rs", "/// :::{bloom}\n\n/// :::\nfn b() {}")
        .file("c.rs", "// :::{bloom}")
        .file("d.rs", "// ::::{bloom}\n/// :::{bloom}\n// :::\n// ::::")
        .run(["inspect"])?
        .expect_failure()
        .workspace()?;
    assert_eq!(snapshot.diagnostics.len(), 4);
    for issue in &snapshot.diagnostics[..3] {
        assert_eq!(issue.line, 1);
        assert!(issue.diagnostic.message.contains("closing fence"));
    }
    assert_eq!(snapshot.diagnostics[3].line, 2);
    assert!(
        snapshot.diagnostics[3]
            .diagnostic
            .message
            .contains("Nested")
    );
    Ok(())
}

#[test]
fn blank_line_detaches_a_directive_even_when_bar_has_its_own_comment() -> Result<()> {
    use bloom_cli_sdk::outlines::AttachmentKind;
    let project = BloomFixture::new().flora(["rust"]).build()?;
    for (extra, newline) in [("", "\n"), ("    // test\n", "\r\n")] {
        let source = format!("fn foo() {{\n    // ...\n\n    // :::{{bloom}}\n    // struct Real {{}}\n    // :::\n    \n{extra}    fn bar() {{}}\n}}").replace('\n', newline);
        project.write("lib.rs", &source)?;
        let snapshot = project.run(["inspect"])?.expect_failure().workspace()?;
        let items = &snapshot.outlines.files["lib.rs"].items;
        let (foo, bar) = (&items[1], &items[2]);
        assert_eq!(foo.attachments.len(), 4);
        assert!(
            foo.attachments
                .iter()
                .all(|a| a.kind == AttachmentKind::StandaloneComment)
        );
        assert_eq!(bar.attachments.len(), usize::from(!extra.is_empty()));
        if let Some(a) = bar.attachments.first() {
            assert_eq!(a.kind, AttachmentKind::Comment);
            assert_eq!(source[a.range.clone()].trim_end(), "// test");
        }
        assert_eq!(snapshot.diagnostics.len(), 1);
        let issue = &snapshot.diagnostics[0].diagnostic;
        assert!(issue.message.contains("standalone comment"));
        assert_eq!(&source[issue.start..issue.end], ":::{bloom}");
        assert!(
            !snapshot
                .declarations
                .iter()
                .any(|d| d.name.as_deref() == Some("Real"))
        );
    }
    Ok(())
}

#[test]
fn outer_docs_and_attributes_start_the_item_even_across_blank_lines() -> Result<()> {
    let source = r#"/// First

// :::{bloom}
// struct First {}
// :::

fn first() {}
#[inline] // internal

// :::{bloom}
// struct Second {}
// :::

fn second() {}
// :::{bloom}
// struct Third {}
// :::
/// Third

fn third() {}
/// :::{bloom}
/// struct Fourth {}
/// :::

fn fourth() {}"#;
    let snapshot = BloomFixture::new()
        .flora(["rust"])
        .file("lib.rs", source)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    assert_eq!(snapshot.roots.len(), 4);
    for (i, root) in snapshot.roots.iter().enumerate() {
        assert_eq!(root.owner, Some(i + 1));
        assert_eq!(snapshot.declarations[root.first].kind, "rust.struct");
    }
    Ok(())
}

#[test]
fn standalone_directives_before_statements_and_at_eof_are_errors() -> Result<()> {
    let source = r#"fn foo() {
    // :::{bloom}
    // struct Example {}
    // :::
    work();
}
// ```text
// :::{bloom}
// :::
// ```
// {bloom:link}`foo`
// :::{bloom:link} foo
// :::
"#;
    let snapshot = BloomFixture::new()
        .flora(["rust"])
        .file("lib.rs", source)
        .run(["inspect"])?
        .expect_failure()
        .workspace()?;
    assert_eq!(
        snapshot
            .diagnostics
            .iter()
            .map(|d| d.line)
            .collect::<Vec<_>>(),
        [2, 11, 12]
    );
    Ok(())
}

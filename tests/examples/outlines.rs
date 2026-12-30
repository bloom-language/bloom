use super::*;
use bloom_cli_sdk::{
    Severity, StartPage,
    outlines::{AttachmentKind, Label, Resolution},
};

#[test]
fn property_resolves_nested_rust_in_the_same_snapshot() -> Result<()> {
    let source = "// 🌿\r\nmod storage {\r\n    pub fn load() {}\r\n}\r\n";
    let project = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("a.bloom", "outline z.rs mod[storage] fn[load]")
        .file("z.rs", source)
        .build()?;
    let result = project.run(["inspect"])?.expect_success().workspace()?;
    let field = result.declarations[0].properties["target"]
        .as_outline()
        .unwrap();
    assert_eq!(field.address.path, "z.rs");
    assert_eq!(field.resolution, Resolution::Resolved { target: 2 });
    let node = result.outlines.follow(field)?;
    assert_eq!(
        node.selector,
        result.outline("z.rs#mod[storage]/fn[load]")?.selector
    );
    let properties = &result.declarations[0].properties;
    assert_eq!(properties["kind"].as_str(), Some("fn"));
    assert_eq!(properties["name"].as_str(), Some("load"));
    assert_eq!(
        properties["content hash"].as_str(),
        Some(node.content_hash.as_str())
    );
    assert_eq!(
        properties["parent"].as_outline().unwrap().resolution,
        Resolution::Resolved { target: 1 }
    );
    assert_eq!(node.provider, "rust.file");
    assert_eq!(node.line, 3);
    assert_eq!(node.selector, field.address.selector);
    assert!(result.outline("z.rs#").is_err());
    assert_eq!(&source[node.start..node.end], "pub fn load() {}");
    project.write("z.rs", "mod storage { pub fn load() { todo!() } }")?;
    let edited = project.run(["inspect"])?.expect_success().workspace()?;
    let next = &edited.outlines.files["z.rs"].items[2];
    assert_eq!(node.identity_hash, next.identity_hash);
    assert_ne!(node.content_hash, next.content_hash);
    Ok(())
}

#[test]
fn outlines_mix_local_headings_and_wrapped_rust() -> Result<()> {
    let md = "# Guide 🌿\n\n```rust\nfn load() {}\n```\n";
    let result = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file("guide.md", md)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let nodes = &result.outlines.files["guide.md"].items;
    assert_eq!(nodes[1].provider, "markdown.file");
    assert_eq!(nodes[1].name, Some(vec!["Guide 🌿".into()]));
    assert_eq!(nodes[2].kind, "code");
    assert_eq!(nodes[2].parent, Some(1));
    assert_eq!(nodes[3].provider, "rust.file");
    assert_eq!(nodes[3].parent, Some(2));
    assert_eq!(
        nodes[3].selector[2].label,
        Label::Hash(nodes[3].identity_hash.clone())
    );
    assert_eq!(nodes[4].parent, Some(3));
    assert_eq!(nodes[4].start, md.find("fn load").unwrap());
    assert_eq!(nodes[4].line, 4);
    assert!(result.roots.is_empty());
    Ok(())
}

#[test]
fn outline_lookup_handles_roots_duplicates_and_missing_targets() -> Result<()> {
    let result = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("src.rs", "fn run() {}\nfn run() {}")
        .file("broken.rs", "fn nope(")
        .file(
            "references.bloom",
            r#"outline src.rs

outline src.rs fn[run]

outline src.rs fn[run]#2

outline src.rs fn[absent]

outline ../secret.rs

outline broken.rs"#,
        )
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let target = |i: usize| {
        result.declarations[i].properties["target"]
            .as_outline()
            .unwrap()
    };
    let resolve = |i| result.outlines.follow(target(i));
    let root = &result.declarations[0].properties;
    assert!(!root.contains_key("parent"));
    assert!(target(0).address.selector.is_empty());
    let children = root["children"].as_list().unwrap();
    assert_eq!(children.len(), 2);
    for (i, child) in children.iter().enumerate() {
        let address = &child.as_outline().unwrap().address;
        assert_eq!(address.selector[0].ordinal, Some(i as u32 + 1));
        assert_eq!(
            result.outlines.resolve(&address.path, &address.selector)?,
            i + 1
        );
    }
    for i in [1, 3, 4] {
        assert_eq!(
            result.declarations[i].properties["lookup error"].as_str(),
            Some(resolve(i).unwrap_err().to_string().as_str())
        );
    }
    assert_eq!(resolve(0)?.parent, None);
    assert!(resolve(1).unwrap_err().to_string().contains("Ambiguous"));
    assert_eq!(resolve(2)?.selector[0].ordinal, Some(2));
    assert_eq!(
        resolve(3).unwrap_err().to_string(),
        "Outline item not found"
    );
    assert_eq!(
        resolve(4).unwrap_err().to_string(),
        "No outline for this workspace path"
    );
    assert_eq!(resolve(5)?.parent, None);
    assert!(
        !result.outlines.files["broken.rs"].items[0]
            .diagnostics
            .is_empty()
    );
    Ok(())
}

#[test]
fn providers_obey_discovery_boundaries() -> Result<()> {
    let result = BloomFixture::new()
        .file(
            "Bloom.toml",
            r#"[flora]
rust = { path = "../flora/rust" }
markdown = { path = "../flora/markdown" }
[discovery]
src = "src"
extensions = { bloom = false, md = false }
"#,
        )
        .file("src/kept.rs", "fn kept() {}")
        .file("src/excluded.md", "# Excluded")
        .file("src/nested/Bloom.toml", "")
        .file("src/nested/hidden.rs", "fn hidden() {}")
        .file("outside.rs", "fn outside() {}")
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    assert_eq!(
        result.outlines.files.keys().collect::<Vec<_>>(),
        ["src/kept.rs"]
    );
    Ok(())
}

#[test]
fn anonymous_field_resolves_by_displayed_hash() -> Result<()> {
    let project = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("types.rs", "struct Pair(u8, bool);")
        .build()?;
    let first = project.run(["inspect"])?.expect_success().workspace()?;
    let field = &first.outlines.files["types.rs"].items[3];
    assert_eq!(field.kind, "field");
    let hash = &field.identity_hash;
    project.write(
        "field.bloom",
        &format!("outline types.rs struct[Pair] field[#{hash}]"),
    )?;
    let next = project.run(["inspect"])?.expect_success().workspace()?;
    let reference = next.declarations[0].properties["target"]
        .as_outline()
        .unwrap();
    assert_eq!(reference.address.selector, field.selector);
    assert_eq!(reference.resolution, Resolution::Resolved { target: 3 });
    Ok(())
}

#[test]
fn start_page_uses_the_snapshot_and_reports_unresolved_addresses() -> Result<()> {
    let project = BloomFixture::new()
        .file("Bloom.toml", "")
        .file("docs/intro.bloom", "req intro {\n    ''Welcome.''\n}")
        .file("lib.rs", "impl Config { fn load() {} fn load() {} }")
        .build()?;
    let initial = project.run(["inspect"])?.expect_success().workspace()?;
    assert_eq!(initial.start_page.as_ref().unwrap().path, "/");
    assert!(initial.start_page.as_ref().unwrap().target.is_none());
    assert_eq!(initial.directories, ["docs"]);
    let open = |address: &str| -> Result<StartPage> {
        project.write(
            "Bloom.toml",
            &format!(
                r#"start-page = "{address}"
[flora]
rust = {{ path = "../flora/rust" }}"#
            ),
        )?;
        Ok(project
            .run(["inspect"])?
            .expect_success()
            .workspace()?
            .start_page
            .unwrap())
    };
    let directory = open("/docs/")?;
    assert_eq!(directory.path, "docs");
    assert!(directory.target.is_none() && directory.error.is_none());
    assert_eq!(open("docs/intro.bloom")?.target, Some(0));
    assert_eq!(open("lib.rs#impl[Config]/fn[%6Coad]#2")?.target, Some(3));
    for address in [
        "../secret.rs",
        "lib.rs#impl[Config]/fn[load]",
        "lib.rs#fn[missing]",
        "lib.rs#fn[bad%]",
        "lib.rs#",
    ] {
        let page = open(address)?;
        assert!(page.target.is_none() && page.error.is_some(), "{page:?}");
    }
    Ok(())
}

#[test]
fn rust_provider_distinguishes_local_structure_from_descendants() -> Result<()> {
    let output = BloomFixture::new()
        .flora(["rust"])
        .file(
            "base.rs",
            "impl Config { fn load() { read(); } fn save() {} }",
        )
        .file(
            "edit.rs",
            "impl Config { fn load() { write(); } fn save() {} }",
        )
        .file(
            "format.rs",
            "impl Config { fn load() {   read( ); } fn save() {} }",
        )
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let items = |path: &str| &output.outlines.files[path].items;
    let (a, b, c) = (items("base.rs"), items("edit.rs"), items("format.rs"));
    assert_eq!(
        a[1].fingerprints.as_ref().unwrap().scheme,
        "bloom.rust.structural.v1"
    );
    assert_eq!(
        a[1].fingerprints.as_ref().unwrap().own,
        b[1].fingerprints.as_ref().unwrap().own
    );
    assert_ne!(
        a[1].fingerprints.as_ref().unwrap().structural,
        b[1].fingerprints.as_ref().unwrap().structural
    );
    assert_ne!(a[2].fingerprints, b[2].fingerprints);
    assert_eq!(a[3].fingerprints, b[3].fingerprints);
    assert_eq!(a[1].fingerprints, c[1].fingerprints);
    assert_ne!(a[1].content_hash, c[1].content_hash);
    Ok(())
}

#[test]
fn recovered_rust_in_markdown_keeps_original_attachment_and_name_ranges() -> Result<()> {
    let source = "# 🌿\n\n```rust\n/// Load 🌿\n#[inline]\npub fn load() {}\nfn broken() { let x = ; }\n```\n";
    let out = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file("guide.md", source)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let items = &out.outlines.files["guide.md"].items;
    let load = &items[4];
    let slice = |range: &std::ops::Range<usize>| &source[range.clone()];
    assert_eq!(slice(load.name_span.as_ref().unwrap()), "load");
    assert_eq!(load.line, 4);
    assert_eq!(load.attachments[0].kind, AttachmentKind::Comment);
    assert_eq!(slice(&load.attachments[0].range).trim_end(), "/// Load 🌿");
    assert_eq!(load.attachments[1].kind, AttachmentKind::Annotation);
    assert_eq!(slice(&load.attachments[1].range), "#[inline]");
    assert!(load.diagnostics.is_empty());
    assert!(items[3].diagnostics.is_empty());
    let err = &items[5].diagnostics[0];
    assert_eq!(err.level, Severity::Error);
    assert!(err.range.start >= source.find("broken").unwrap());
    Ok(())
}

#[test]
fn markdown_sections_are_selectable_without_demo_or_rust() -> Result<()> {
    let source = "Guide 🌿\n========\n\n## *Load* `cfg`\n\n~~~rust\nfn load() {}\n~~~\n\n## Save\n\n```text\n# Example\n```\n\n# End\n";
    let snapshot = BloomFixture::new()
        .flora(["markdown"])
        .file("guide.md", source)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let load = snapshot.outline("guide.md#heading[Guide 🌿]/heading[Load cfg]")?;
    assert_eq!(&source[load.name_span.clone().unwrap()], "*Load* `cfg`");
    assert_eq!(load.end, source.find("## Save").unwrap());
    let fence = snapshot.outline("guide.md#heading[Guide 🌿]/heading[Load cfg]/code[rust]")?;
    assert_eq!(fence.provider, "markdown.file");
    assert_eq!(snapshot.outline("guide.md#heading[End]")?.parent, Some(0));
    let items = &snapshot.outlines.files["guide.md"].items;
    assert_eq!(
        items.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(),
        [
            "document", "heading", "heading", "code", "heading", "code", "heading"
        ]
    );
    assert_eq!(
        snapshot
            .outline("guide.md#heading[Guide 🌿]/heading[Save]/code[text]")?
            .line,
        12
    );
    Ok(())
}

#[test]
fn demo_does_not_claim_markdown() -> Result<()> {
    let snapshot = BloomFixture::new()
        .flora(["demo"])
        .file("guide.md", "# Guide")
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    assert!(!snapshot.files.contains_key("guide.md"));
    Ok(())
}

#[test]
fn markdown_delegates_only_contiguous_rust_and_preserves_crlf() -> Result<()> {
    let source = "# Example\r\n\r\n```rust ignore\r\nfn first() {}\r\nfn second() {}\r\n```\r\n\r\n> ```rust\r\n> fn hidden() {}\r\n> ```\r\n";
    let snapshot = BloomFixture::new()
        .flora(["markdown", "rust"])
        .file("example.md", source)
        .run(["inspect"])?
        .expect_success()
        .workspace()?;
    let nodes = &snapshot.outlines.files["example.md"].items;
    assert_eq!(nodes.iter().filter(|n| n.kind == "code").count(), 1);
    let functions = nodes.iter().filter(|n| n.kind == "fn").collect::<Vec<_>>();
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[1].line, 5);
    assert_eq!(
        &source[functions[1].start..functions[1].end],
        "fn second() {}"
    );
    Ok(())
}

#[test]
fn occurrences_cross_from_markdown_into_rust_and_back() -> Result<()> {
    let project = BloomFixture::new()
        .flora(["markdown", "rust", "demo"])
        .file("guide.md", "# Guide\n\n```rust\nfn load() {}\n```\n")
        .file("links.bloom", "outline guide.md heading[Guide] code[rust]")
        .build()?;
    let first = project.run(["inspect"])?.expect_success().workspace()?;
    let fence = &first.declarations[0].properties;
    let embedded = fence["children"].as_list().unwrap()[0]
        .as_outline()
        .unwrap();
    let rust = first.outlines.follow(embedded)?;
    assert_eq!(rust.provider, "rust.file");
    let selector = format!(
        "outline guide.md heading[Guide] code[rust] {}[#{}]",
        rust.kind, rust.identity_hash
    );
    project.write("links.bloom", &format!("{selector}\n\n{selector} fn[load]"))?;
    let next = project.run(["inspect"])?.expect_success().workspace()?;
    let root = &next.declarations[0].properties;
    let function = &next.declarations[1].properties;
    assert_eq!(root["target"].as_outline(), Some(embedded));
    assert_eq!(root["parent"].as_outline(), fence["target"].as_outline());
    assert_eq!(function["parent"].as_outline(), Some(embedded));
    assert_eq!(
        function["target"].as_outline(),
        root["children"].as_list().unwrap()[0].as_outline()
    );
    assert_eq!(function["name"].as_str(), Some("load"));
    Ok(())
}

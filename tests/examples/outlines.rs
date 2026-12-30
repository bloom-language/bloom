use super::*;

#[test]
fn property_resolves_nested_rust_in_the_same_snapshot() -> Result<()> {
    let source = "// 🌿\r\nmod storage {\r\n    pub fn load() {}\r\n}\r\n";
    let project = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("a.bloom", "outline z.rs mod[storage] fn[load]")
        .file("z.rs", source)
        .build()?;
    let result = project.run(["inspect"])?.expect_success().json()?;
    let field = &result["declarations"][0]["properties"]["target"];
    assert_eq!(field["$outline"]["path"], "z.rs");
    assert_eq!(field["target"], 2);
    let node = &result["outlines"]["z.rs"]["items"][2];
    assert_eq!(node["provider"], "rust.file");
    assert_eq!(node["line"], 3);
    assert_eq!(node["selector"], field["$outline"]["selector"]);
    let start = node["start"].as_u64().unwrap() as usize;
    let end = node["end"].as_u64().unwrap() as usize;
    assert_eq!(&source[start..end], "pub fn load() {}");
    project.write("z.rs", "mod storage { pub fn load() { todo!() } }")?;
    let edited = project.run(["inspect"])?.expect_success().json()?;
    let next = &edited["outlines"]["z.rs"]["items"][2];
    assert_eq!(node["identity_hash"], next["identity_hash"]);
    assert_ne!(node["content_hash"], next["content_hash"]);
    Ok(())
}

#[test]
fn outlines_mix_local_headings_and_wrapped_rust() -> Result<()> {
    let md = "# Guide 🌿\n\n```rust\nfn load() {}\n```\n";
    let result = BloomFixture::new()
        .flora(["demo", "rust"])
        .file("guide.md", md)
        .run(["inspect"])?
        .expect_success()
        .json()?;
    let nodes = &result["outlines"]["guide.md"]["items"];
    assert_eq!(nodes[1]["provider"], "demo.markdown");
    assert_eq!(nodes[1]["name"], json!(["Guide 🌿"]));
    assert_eq!(nodes[2]["kind"], "code");
    assert_eq!(nodes[3]["provider"], "rust.file");
    assert_eq!(nodes[3]["parent"], 2);
    assert_eq!(
        nodes[3]["selector"][1]["label"]["hash"],
        nodes[3]["identity_hash"]
    );
    assert_eq!(nodes[4]["parent"], 3);
    assert_eq!(nodes[4]["start"], md.find("fn load").unwrap());
    assert_eq!(nodes[4]["line"], 4);
    assert!(result["roots"].as_array().unwrap().is_empty());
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
        .json()?;
    let target = |i: usize| &result["declarations"][i]["properties"]["target"];
    assert_eq!(target(0)["target"], 0);
    assert!(target(1)["error"].as_str().unwrap().contains("Ambiguous"));
    assert_eq!(target(2)["target"], 2);
    assert_eq!(target(3)["error"], "Outline item not found");
    assert_eq!(target(4)["error"], "No outline for this workspace path");
    assert!(
        target(5)["error"]
            .as_str()
            .unwrap()
            .contains("Invalid Rust")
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
demo = { path = "../flora/demo" }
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
        .json()?;
    assert_eq!(
        result["outlines"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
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
    let first = project.run(["inspect"])?.expect_success().json()?;
    let field = &first["outlines"]["types.rs"]["items"][3];
    assert_eq!(field["kind"], "field");
    let hash = field["identity_hash"].as_str().unwrap();
    project.write(
        "field.bloom",
        &format!("outline types.rs struct[Pair] field[#{hash}]"),
    )?;
    let next = project.run(["inspect"])?.expect_success().json()?;
    let reference = &next["declarations"][0]["properties"]["target"];
    assert_eq!(reference["$outline"]["selector"], field["selector"]);
    assert_eq!(reference["target"], 3);
    Ok(())
}

#[test]
fn start_page_uses_the_snapshot_and_reports_unresolved_addresses() -> Result<()> {
    let project = BloomFixture::new()
        .file("Bloom.toml", "")
        .file("docs/intro.bloom", "req intro {\n    ''Welcome.''\n}")
        .file("lib.rs", "impl Config { fn load() {} fn load() {} }")
        .build()?;
    let initial = project.run(["inspect"])?.expect_success().json()?;
    assert_eq!(initial["start_page"]["path"], "/");
    assert!(initial["start_page"]["target"].is_null());
    assert_eq!(initial["directories"], serde_json::json!(["docs"]));
    let open = |address: &str| -> Result<serde_json::Value> {
        project.write(
            "Bloom.toml",
            &format!(
                r#"start-page = "{address}"
[flora]
rust = {{ path = "../flora/rust" }}"#
            ),
        )?;
        Ok(project.run(["inspect"])?.expect_success().json()?["start_page"].clone())
    };
    let directory = open("/docs/")?;
    assert_eq!(directory["path"], "docs");
    assert!(directory["target"].is_null() && directory["error"].is_null());
    assert_eq!(open("docs/intro.bloom")?["target"], 0);
    assert_eq!(open("lib.rs#impl[Config]/fn[%6Coad]#2")?["target"], 3);
    for address in [
        "../secret.rs",
        "lib.rs#impl[Config]/fn[load]",
        "lib.rs#fn[missing]",
        "lib.rs#fn[bad%]",
        "lib.rs#",
    ] {
        let page = open(address)?;
        assert!(
            page["target"].is_null() && page["error"].is_string(),
            "{page}"
        );
    }
    Ok(())
}

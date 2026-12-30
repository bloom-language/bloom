use super::*;

#[test]
fn configured_name_must_match_component() -> Result<()> {
    BloomFixture::new()
        .file(
            "Bloom.toml",
            r#"
        [flora]
        ferris = { path = "../flora/rust" }
    "#,
        )
        .run(["inspect"])?
        .expect_failure()
        .expect_stderr(expect![
            "Error: Bloom.toml selects ferris but the component exports rust\n"
        ]);
    Ok(())
}

#[test]
fn empty_manifest_discovers_core_recursively() -> Result<()> {
    BloomFixture::new()
        .file("Bloom.toml", "")
        .file(
            "spec/requirements.bloom",
            r#"
            req persistence {
                '''
                Saved settings survive application restarts.
                '''
            }

            req privacy {
                ''Settings remain local.''
            } // trailing comment
        "#,
        )
        .file("target/ignored.bloom", "invalid")
        .file(".gitignore", "hidden.bloom")
        .file("hidden.bloom", "invalid")
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![[r#"
            core.spec-requirement persistence
                | Saved settings survive application restarts.
            core.spec-requirement privacy
                | Settings remain local.
        "#]]);
    Ok(())
}

#[test]
fn rust_is_unavailable_by_default() -> Result<()> {
    let output = BloomFixture::new()
        .file("Bloom.toml", "")
        .file("example.bloom", "fn load() {}")
        .run(["inspect"])?
        .expect_failure()
        .expect_declarations(expect![[r#"
            error
        "#]])
        .json()?;
    assert_eq!(
        output["diagnostics"][0]["message"],
        "No matching declaration kind"
    );
    Ok(())
}

#[test]
fn mixed_roots_and_embedded_buds() -> Result<()> {
    let output = BloomFixture::new()
        .flora(["rust", "mermaid"])
        .file(
            "design.bloom",
            r#"
            req storage {
                ''Preserve user settings.''
            }

            fn load() {
                flowchart { start --> finish }
            }
        "#,
        )
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![[r#"
            core.spec-requirement storage
                | Preserve user settings.
            rust.function load
                mermaid.flowchart
                    | start --> finish
        "#]])
        .json()?;
    assert_eq!(output["roots"].as_array().unwrap().len(), 2);
    assert_eq!(output["roots"][1]["file"], "design.bloom");
    assert_eq!(output["roots"][1]["line"], 5);
    Ok(())
}

#[test]
fn discovery_selectors_are_local_and_cannot_enable_flora() -> Result<()> {
    let project = BloomFixture::new()
        .flora(["mermaid", "demo"])
        .file(
            "diagram.bloom",
            r#"
            :::{bloom} mermaid
            flowchart { start --> finish }
            :::

            :::{bloom} demo.chart
            flowchart { start --> finish }
            :::

            flowchart { start --> finish }
        "#,
        )
        .build()?;
    let result = project
        .run(["inspect"])?
        .expect_failure()
        .expect_declarations(expect![[r#"
            mermaid.flowchart
                | start --> finish
            demo.chart
                | flowchart { start --> finish }
            error
        "#]])
        .json()?;
    assert_eq!(
        result["diagnostics"][0]["candidates"],
        json!(["demo.chart", "mermaid.flowchart"])
    );
    project.write(
        "Bloom.toml",
        r#"[flora]
demo = { path = "../flora/demo" }"#,
    )?;
    let result = project.run(["inspect"])?.expect_failure().json()?;
    assert_eq!(
        result["diagnostics"][0]["message"],
        "Unknown flora: mermaid"
    );
    Ok(())
}

#[test]
fn source_root_is_relative_to_manifest() -> Result<()> {
    BloomFixture::new()
        .file(
            "Bloom.toml",
            r#"[discovery]
src = "spec""#,
        )
        .file("spec/nested/a.bloom", "req inside {\n    ''Inside.''\n}")
        .file("other.bloom", "invalid")
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![[r#"
            core.spec-requirement inside
                | Inside.
        "#]]);
    Ok(())
}

#[test]
fn missing_manifest() -> Result<()> {
    BloomFixture::new()
        .run(["inspect"])?
        .expect_failure()
        .expect_stderr(expect!["Error: No enclosing Bloom.toml\n"]);
    Ok(())
}

#[test]
fn registry_package_override_and_lock_recovery() -> Result<()> {
    // Cargo's local patch exercises the generated dependency edge without
    // publishing the sample package or depending on crates.io availability.
    let config = format!(
        r#"
        [net]
        offline = true
        [patch.crates-io]
        bloom-rust = {{ path = "{}/flora/rust" }}
    "#,
        env!("CARGO_MANIFEST_DIR")
    );
    let project = BloomFixture::new()
        .file(
            "Bloom.toml",
            r#"
        [flora]
        rust = { package = "bloom-rust", version = "0.1" }
    "#,
        )
        .file(".cargo/config.toml", &config)
        .file("example.bloom", "fn load() {}")
        .build()?;
    project
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![[r#"
        rust.function load
            | fn load() {}
    "#]]);
    let lock = project.read("Bloom.lock")?;
    assert!(lock.contains("bloom-rust"));
    project.write(
        "Bloom.toml",
        r#"[flora]
rust = { package = "bloom-rust", version = "99" }"#,
    )?;
    project.run(["inspect"])?.expect_failure();
    assert_eq!(lock, project.read("Bloom.lock")?);
    Ok(())
}

#[test]
fn short_registry_name_selects_prefixed_package() -> Result<()> {
    let checkout = env!("CARGO_MANIFEST_DIR");
    let package = format!(
        r#"
        [workspace]
        [package]
        name = "flora-rust"
        version = "1.0.0"
        edition = "2024"
        [lib]
        path = "{checkout}/flora/rust/src/lib.rs"
        crate-type = ["cdylib"]
        [dependencies]
        bloom-sdk = {{ path = "{checkout}/flora/sdk" }}
        syn = {{ version = "2", features = ["full"] }}
        proc-macro2 = {{ version = "1", features = ["span-locations"] }}

    "#
    );
    let project = BloomFixture::new()
        .file("Bloom.toml", "[flora]\nrust = \"1.0\"")
        .file("stand-in/Cargo.toml", &package)
        .file(
            ".cargo/config.toml",
            r#"
            [net]
            offline = true
            [patch.crates-io]
            flora-rust = { path = "stand-in" }
        "#,
        )
        .file("test.bloom", "fn ready() {}")
        .build()?;
    project.run(["build"])?.expect_success();
    let lock = project.read("Bloom.lock")?;
    assert!(lock.contains("flora-rust"));
    project
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![[r#"
        rust.function ready
            | fn ready() {}
    "#]]);
    assert_eq!(lock, project.read("Bloom.lock")?);
    Ok(())
}

#[test]
fn invalid_selectors_are_diagnosed_at_the_directive() -> Result<()> {
    let result = BloomFixture::new()
        .file("Bloom.toml", "")
        .file(
            "spec.bloom",
            r#"
        :::{bloom} nonexistent
        req a {
            ''First.''
        }
        :::

        :::{bloom} core.absent
        req b {
            ''Second.''
        }
        :::

        :::{bloom}
        req c {
            ''Third.''
        }
        :::
    "#,
        )
        .run(["inspect"])?
        .expect_failure()
        .expect_declarations(expect![[r#"
            error
            error
            error
        "#]])
        .json()?;
    let issues = result["diagnostics"].as_array().unwrap();
    assert_eq!(issues.len(), 3);
    assert_eq!(issues[0]["message"], "Unknown flora: nonexistent");
    assert_eq!(
        issues[1]["message"],
        "Unknown declaration kind: core.absent"
    );
    assert_eq!(issues[2]["line"], 13);
    assert_eq!(
        issues[2]["message"],
        "Expected a flora or kind selector in a standalone file"
    );
    Ok(())
}

#[test]
fn discovery_can_be_disabled() -> Result<()> {
    BloomFixture::new()
        .file("Bloom.toml", "[discovery.extensions]\nbloom = false")
        .file("not-read.bloom", "invalid")
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![""]);
    Ok(())
}

#[test]
fn invalid_local_flora_paths_are_rejected_before_building() -> Result<()> {
    for path in ["../..", "../target", "absent", "ignored", "not-a-crate"] {
        let manifest = format!("[flora]\nrust = {{ path = {path:?} }}");
        BloomFixture::new()
            .file("Bloom.toml", &manifest)
            .file(".gitignore", "ignored/")
            .file(
                "ignored/Cargo.toml",
                "[package]\nname = 'ignored'\nversion = '0.1.0'",
            )
            .file("not-a-crate/readme", "")
            .run(["build"])?
            .expect_failure();
    }
    Ok(())
}

#[test]
fn source_locations_survive_duplicate_anonymous_roots() -> Result<()> {
    let output = BloomFixture::new()
        .flora(["mermaid"])
        .file(
            "spec.bloom",
            "flowchart { a --> b }\n\nflowchart { a --> b }",
        )
        .run(["inspect"])?
        .expect_success()
        .json()?;
    assert_eq!(output["roots"][0]["start"], 0);
    assert_eq!(output["roots"][1]["start"], 23);
    assert_ne!(
        output["declarations"][0]["identity"],
        output["declarations"][1]["identity"]
    );
    Ok(())
}

#[test]
fn malformed_source_cannot_disappear_during_recovery() -> Result<()> {
    let output = BloomFixture::new()
        .file("Bloom.toml", "")
        .file("a.bloom", "req unfinished {\n    '''missing closer")
        .file("b.bloom", ":::{bloom} core\nreq foo {\n    ''Hi''\n}")
        .file("c.bloom", "req valid {\n    ''OK''\n}\n\n]")
        .file("comments.bloom", "// only a comment")
        .run(["inspect"])?
        .expect_failure()
        .json()?;
    let issues = output["diagnostics"].as_array().unwrap();
    assert_eq!(issues[0]["message"], "Expected }");
    assert_eq!(issues[1]["message"], "Unclosed intent");
    let locations: Vec<_> = issues
        .iter()
        .map(|d| json!([d["file"], d["line"]]))
        .collect();
    assert_eq!(
        json!(locations),
        json!([
            ["a.bloom", 2],
            ["a.bloom", 2],
            ["b.bloom", 1],
            ["c.bloom", 5]
        ])
    );
    Ok(())
}

#[test]
fn invalid_manifests_do_not_fall_back_to_defaults() -> Result<()> {
    for manifest in [
        "[flora]\nrust = 1.0",
        "[flora]\nrust = \"not a version\"",
        "[discovery]\nsource = \"spec\"",
        "[discovery.extensions]\nbloom = \"false\"",
        "[discovery.extensions]\nunknown = true",
    ] {
        BloomFixture::new()
            .file("Bloom.toml", manifest)
            .run(["inspect"])?
            .expect_failure()
            .expect_stdout(expect![""]);
    }
    Ok(())
}

#[test]
fn requirement_intents_are_distinct_paragraphs() -> Result<()> {
    let output = BloomFixture::new()
        .file("Bloom.toml", "")
        .file(
            "requirements.bloom",
            r#"
            req config {
                ''Store the user's configuration.''

                ''An unmatched } in prose is fine.''
            }
        "#,
        )
        .run(["inspect"])?
        .expect_success()
        .expect_declarations(expect![[r#"
            core.spec-requirement config
                | Store the user's configuration.
                |
                | An unmatched } in prose is fine.
        "#]])
        .json()?;
    let nodes = output["roots"][0]["parse"]["records"].as_array().unwrap();
    let intents: Vec<_> = nodes
        .iter()
        .filter(|n| n["kind"] == "core.intent")
        .collect();
    assert_eq!(intents.len(), 2);
    assert!(
        intents
            .iter()
            .all(|n| n["context"] == "core.requirement-body")
    );
    assert!(intents[0]["end"].as_u64() < intents[1]["start"].as_u64());
    Ok(())
}

#[test]
fn requirement_body_must_be_braced_and_use_paragraph_boundaries() -> Result<()> {
    let output = BloomFixture::new()
        .file("Bloom.toml", "")
        .file("legacy.bloom", "req legacy ''Missing braces.''")
        .file("inline.bloom", "req inline { ''Same line.'' }")
        .file(
            "adjacent.bloom",
            "req adjacent {\n    ''One.''\n    ''Two.''\n}",
        )
        .file("empty.bloom", "req empty {\n}")
        .run(["inspect"])?
        .expect_failure()
        .expect_declarations(expect![[r#"
            core.spec-requirement adjacent
                | One.
            core.spec-requirement empty
            core.spec-requirement inline
                | req inline { ''Same line.'' }
            core.spec-requirement legacy
                | req legacy ''Missing braces.''
        "#]])
        .json()?;
    let files: Vec<_> = output["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "adjacent.bloom",
            "empty.bloom",
            "inline.bloom",
            "legacy.bloom"
        ]
    );
    Ok(())
}

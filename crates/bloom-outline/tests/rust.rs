use bloom_outline::{Item, Rust, outline};

fn parse(source: &str) -> Item {
    outline::<Rust>(source).unwrap()
}

#[test]
fn rust_uses_multipart_impl_names_and_preserves_inner_docs() {
    let source = "//! Tools\n/// An implementation\nimpl Read for Buffer { fn read() {} }";
    let root = parse(source);
    assert_eq!(root.attachments.len(), 1);
    let implementation = &root.children[0];
    assert_eq!(implementation.name.as_ref().unwrap(), &["Buffer", "Read"]);
    assert_eq!(
        &source[implementation.name_span.clone().unwrap()],
        "Read for Buffer"
    );
    assert_eq!(implementation.attachments.len(), 1);
    assert_eq!(implementation.children[0].kind, "fn");
}

#[test]
fn comments_and_literal_whitespace_have_distinct_semantics() {
    let original = parse("/// Save data\nfn save() { log(\"a b\"); }");
    let formatted = parse("/// Save\n/// data\nfn save() { /* irrelevant */ log( \"a b\" ); }");
    let changed = parse("/// Save data\nfn save() { log(\"a  b\"); }");
    let docs = parse("/// Delete data\nfn save() { log(\"a b\"); }");
    assert_eq!(original.structural, formatted.structural);
    assert_ne!(original.structural, changed.structural);
    assert_ne!(original.structural, docs.structural);
}

#[test]
fn own_hash_ignores_added_methods() {
    let a = parse("impl S { fn a() {} }");
    let b = parse("impl S { fn a() {} fn b() {} }");
    assert_eq!(a.children[0].own, b.children[0].own);
    assert_ne!(a.children[0].structural, b.children[0].structural);
}

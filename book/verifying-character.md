# Verifying `Character`

Given the [`Character` declaration](character.md), how does the Rust flora decide whether the implementation satisfies it?

> **`A-rust-correspondence`**: **A Rust struct is linked to its Bloom declaration by a source comment**
> Property: A [source link](references.md) written as a shorthand or fenced `{bloom:link}` directive targeting `path` preceding a Rust struct associates that item with the Bloom declaration at `path`. Attributes on the struct may appear between the comment and the item. The path identifies a Bloom declaration, not a Rust module. The Rust struct kind validates an empty-options, empty-body link as implementation correspondence. Its verification criteria require exactly one corresponding Rust struct; the link supplies correspondence but does not establish the other criteria.
> Authority: `R-rust-declaration-intent`
> - Criterion `tagged-struct` [test]: Declare `Character` in `character.md` and tag a Rust struct with a shorthand or fenced `{bloom:link}` directive targeting `character.md:Character`, both with and without an intervening derive attribute. Resolve that struct as the subject of the declaration.
> - Criterion `missing-or-ambiguous` [test]: Provide zero tagged structs and then two structs tagged with the same declaration path. Report missing and ambiguous correspondence respectively rather than selecting a same-named or nearby struct.
> - Criterion `tag-is-not-proof` [test]: Tag a struct that lacks a required field. Resolve the correspondence but fail the field criterion. A tag with an unresolved declaration path is an error.

## Finding the implementation

```rust,ignore
// {bloom:link}`character.md:Character`
#[derive(Serialize)]
struct Character {
    name: String,
    attributes: BTreeMap<String, AttributeScore>,
    pack: Vec<Item>,
    equipped: Vec<Item>,
}
```

The path `character.md:Character` identifies the `Character` declaration in the workspace-root `character.md` from the worked example. Bloom must find exactly one Rust struct tagged with a shorthand or fenced `{bloom:link}` directive targeting `character.md:Character`. Zero matches leave the declaration without an implementation. Two matches leave it ambiguous. With one match, the verifier has a specific struct whose fields it can inspect.

For this example, assume `AttributeScore` enforces the inclusive range 1–18, `pack` contains carried items, and `equipped` contains worn items. These facts would need support from the implementation. A type name alone gives insufficient evidence for the numeric bounds.

## Assigning fields and assessing intent

1. Each named field claims its Rust counterpart by name. `name` must have type `String`. `attributes` must exist even though the author described its type in prose. A missing named field fails its criterion.
2. For `attributes`, the model assesses whether the map and the definition of `AttributeScore` satisfy the quoted type description. A map with unrestricted integer values would require further evidence for the bounds.
3. The model receives the remaining Rust fields and the prose field entries together. Here it can assign `pack` and `equipped` to inventory and explain how both contribute. If the Bloom author adds `''data to track active quests''` and the Rust author adds `quest_log`, the model considers both descriptions in one assignment. A Rust field can be claimed only once.
4. The verifier checks coverage. Add `cached_hash: u64` to the Rust struct and the assignment above leaves `cached_hash` unclaimed. The original declaration fails. Put `..` on a final line after the inventory entry in the Bloom struct and that same assignment passes. Removing `name` still fails, as would an implementation with no inventory storage.

## Rendering a criterion as a prompt

For the quoted type of `attributes`, a possible Markdown rendering is:

> Does the type of `Character.attributes` represent a map from attribute names to integers from 1 through 18? Identify the key and value types and cite the definition or constraint that establishes the bounds.

The criterion for the concrete `name: String` field can also be rendered in Markdown and checked directly in code. An open design question is how the inventory and active-quest criteria refer to their shared field assignment.

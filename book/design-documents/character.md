# From Character to verification criteria

We started with a struct whose author knows its public shape better than its eventual storage layout. The name must be a `String`. Attribute values must be integers in the range 1–18. Inventory can take whatever representation makes sense for the game. All three statements fit in one [Bloom declaration](../character.md#a-struct-declaration).

The position of an intent determines the question to ask. In `attributes: ''map from attribute names to integers from 1-18''`, Rust code can find the field before involving a model. Given `BTreeMap<String, AttributeScore>`, the model needs evidence from the definition of `AttributeScore` to assess the bounds. For `name: String`, the verifier can check both the field and its type directly. The outer paragraph parser preserves the `#[derive(Serialize)]` attribute along with the struct. The Rust flora gives that attribute its meaning.

A whole-field intent poses a different problem. Which fields store inventory? In the [worked verification](../verifying-character.md), Bloom first locates the single struct tagged with a shorthand or fenced `{bloom:link}` directive targeting `character.md:Character`. The named entries claim their fields. The model can then assign both `pack` and `equipped` to inventory. If the author adds an intent for active quests, the model sees both descriptions and all remaining fields together. Asking about each description in isolation could let the same field satisfy two claims. Rust code can check exclusivity and coverage once the model returns the assignment.

The `cached_hash` example settled what happens to leftovers. Adding this field to a conforming implementation makes the original specification fail. Adding trailing `..` to the specification admits it. Both versions still require a name and storage for inventory. Field coverage has a requirement today. A dedicated verification anchor for the claim and assignment procedure is still open.

A criterion can also have a Markdown rendering. A human can read the question about attribute bounds, or a verifier can use it as a model prompt. Concrete criteria can have readable renderings too. How several criteria refer to the same model-generated assignment remains open.

The correspondence comment contains a shorthand or fenced `{bloom:link}` directive targeting `path`, where the path identifies the Bloom declaration. This keeps the association in Rust source without requiring a Rust attribute macro. The link identifies the subject to inspect; it supplies no evidence that the subject satisfies the declaration.

## Resulting records

- Requirements — [R-rust-declaration-intent](../requirements.md#R-rust-declaration-intent), [R-field-coverage](../requirements.md#R-field-coverage), [R-verification-graph](../requirements.md#R-verification-graph).
- Decisions — none recorded separately for this discussion.
- Anchors — [A-rust-correspondence](../verifying-character.md#A-rust-correspondence), [A-rust-declaration-grammar](../character.md#A-rust-declaration-grammar), [A-declaration-graph](../verification.md#A-declaration-graph).

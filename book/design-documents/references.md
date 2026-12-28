# Addressing declarations and linking artifacts

The motivating case is a Rust struct whose source comment says which Bloom declaration it implements. We also want a test to refer to a requirement, and code to refer to a declaration produced by blossoming. Those relationships need precise targets without requiring authors to set up a namespace first.

## Expose the file path

We considered logical dotted names such as `configuration.Configuration`, deriving a default namespace from directories, and configuring roots such as `spec` and `src` to strip prefixes. The simpler choice exposes the workspace-relative file path, including its extension: `spec/configuration.bloom:Configuration`. Paths beginning with `./` or `../` instead resolve relative to the referring file’s directory. Moving the root declaration’s file requires updating references; moving a list contribution preserves its destination-owned declaration address. There is no implicit namespace configuration to discover.

The first unescaped colon separates file and declaration paths. Backslash escapes whatever comes next, so `\:` is a literal colon and `\\` is a literal backslash. Slash-separated directory paths work across platforms. Declaration names and path components use identifiers with optional hyphens; dots separate components and cannot be introduced into names by escaping.

## Links belong to target kinds

The common correspondence link needs only a target. Prefer a single comment such as `` // {bloom:link}`foo` `` so the target is visible next to the item. The `bloom:` prefix distinguishes these links from other Markdown directives. Both forms use the same reference resolver, outline owner and validation call.

Fenced `{bloom:link}` directives provide a declaration reference argument, a list of options, and a body. They work in Markdown and in Rust line comments. We considered inline MyST roles, colon-qualified role names, and inline options. Fences give metadata and longer explanations a natural place without making the link body double as the target reference.

The target declaration instance implements `validate-incoming-link`, receiving the source `NodeId`, options, body, and host inspection context. This replaces static accepted-tag lists, including the earlier `default`/`custom(string)` variant. A `tag` option can express the same distinctions, but each target decides which inputs make sense. Validation can depend on both the instance’s contents and the source node.

Loading checks target resolution and invokes validation. It does not require every obligation to be satisfied: a specification with no implementing struct is still meaningful to load and inspect. The struct kind’s correspondence criterion checks for exactly one implementing struct. A valid test association is not proof of a requirement.

These incoming source links are separate from the outgoing declaration-to-declaration relationships a declaration contributes through its link methods. Both appear in the verification graph, but their source nodes and interpretation differ.

## Declaration nodes and outline nodes

We considered making Bloom declarations outline nodes. The inspected trust-but-verify model identifies artifact items with a file path and language-specific outline selector, and associates comments with owning items. That provides the source of a comment link. It does not provide a natural identity for every synthesized declaration.

The source inspection used the local trust-but-verify crate at revision `c5360d0d`: `outline/contents.rs` for paths and selectors, outline items and attachments for comment ownership, and `domain.rs` for graph node addressing. This was design research, not an executed integration test.

Declaration nodes therefore remain distinct. A declaration can be embedded in a Rust comment while the enclosing Rust item has its own outline node. A blossom can exist without source text. Neither case requires a fabricated artifact selector.

## Existing Markdown ownership

Inspection of `outline/markdown.rs`, `outline/markdown_tests.rs`, and `md/requirements/sdk/sources/markdown.md` at `c5360d0d` confirms that Markdown sections, paragraphs, colon directives, and code fences already have outline nodes. Both fence forms create anonymous `block` nodes, but only colon bodies are outlined recursively as Markdown. This was source inspection, not a fresh test run.

Bloom uses the nearest enclosing outline container outside the `{bloom:link}` directive as its source. The directive’s block and body descendants are excluded. Rust continues to use the owning item supplied by comment attachment. This makes source ownership independent of the two fence forms even though their internal Markdown outlines differ.

Creating or naming outline regions belongs to trust-but-verify. The possible `{outline}` naming convention and `{linked}` convenience syntax are deferred to [habeas-codicem#77](https://github.com/nikomatsakis/habeas-codicem/issues/77); Bloom adds neither construct. Existing Markdown containers already provide owners. The distinction remains useful: a link body is input to validation, while the enclosing artifact’s content is the subject being linked.

## Blossoming adds path components

A rule can produce an addressable child `Foo` beneath `Configuration`, then another rule can produce `Bar` beneath `Foo`. Their reference is `spec/configuration.bloom:Configuration.Foo.Bar`. Each rule supplies stable components unique beneath the parent. Components are distinct from declaration names: an anonymous declaration can still have an address assigned by its parent’s rule.

The parent supplies the optional address component at instantiation. Its buds expose host handles for the products. Named address paths let source comments resolve to generated declarations after expansion. Repeated expansion must preserve those paths and reach the same fixed point; duplicate components beneath one parent are errors.

## Open questions

- Authored children and list contributions use their owning declaration’s hierarchy, as do blossoms. Contribution cycles still need a policy.
- Must every blossom have an externally usable component? If not, how does the host recognize repeated unnamed products to reach a fixed point? The optional component in the interface preserves this question; it does not define the deduplication algorithm.
- The WIT represents node IDs as outline/fresh variants and exposes host-owned declaration views. The host searches the roots and their buds. Handling a constructor that needs a complete lookup while buds are still being discovered remains open.
- The initial option syntax uses string key/value pairs. Richer YAML values and inline attribute syntax remain outside this change.

## Resulting records

- Requirements — [R-declaration-links](../requirements.md#R-declaration-links), [R-verification-graph](../requirements.md#R-verification-graph), [R-blossoming](../requirements.md#R-blossoming).
- Decisions — [D-declaration-addresses](../requirements.md#D-declaration-addresses).
- Anchors — [A-declaration-reference](../references.md#A-declaration-reference), [A-incoming-links](../references.md#A-incoming-links), [A-flora-kinds](../flora.md#A-flora-kinds), [A-blossoming](../flora.md#A-blossoming), [A-declaration-graph](../verification.md#A-declaration-graph), [A-flora-component](../component.md#A-flora-component), [A-rust-correspondence](../verifying-character.md#A-rust-correspondence).

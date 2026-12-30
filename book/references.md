# References and links

A declaration reference identifies a Bloom declaration by its root declaration’s file and declaration path. A shorthand or fenced directive in Markdown or a source comment can link an artifact's outline node to that declaration. The target declaration's kind determines what the link means.

> **`A-declaration-reference`**: **References resolve by explicit file and declaration path**
> Property: A declaration reference follows the syntax in [Writing a reference](#writing-a-reference): either a bare declaration name or a file path including its extension followed by the first unescaped colon and a dotted declaration path. Explicit paths are workspace-relative unless they begin with `./` or `../`. A bare name searches all configured project sources and must have exactly one match. A backslash escapes the next character in either part; a trailing backslash is invalid. Resolution requires exactly one target and never substitutes a Rust module path or a filename-derived namespace.
> Authority: `R-declaration-links`; `D-declaration-addresses`
> - Criterion `workspace-path` [test]: Resolve `spec/configuration.bloom:Configuration` from comments in two different directories, one beneath a nested manifest, to the same declaration. Distinguish it from declarations in `src/configuration.bloom` and `spec/configuration.md`. Exercise slash-separated references on Windows and Unix.
> - Criterion `local-path` [test]: From two different source directories, resolve `./foo.md:Foo` and `../foo.md:Foo` relative to each referring file while resolving `spec/foo.md:Foo` from the workspace root. Apply the same rules to list destinations.
> - Criterion `identifiers` [test]: Accept `Foo`, `_foo2`, and `foo-bar` as names and address components. Reject empty names, leading digits or hyphens, whitespace, colons, dots within a component, and non-ASCII letters, including attempts to introduce forbidden characters through escaping.
> - Criterion `escaping` [test]: Resolve a filename containing a colon using `\:`, a literal backslash using `\\`, and an ordinary identifier character through escaping. Check that escaping an ordinary character yields that character and that an escaped separator is not subsequently split. Reject a trailing backslash.
> - Criterion `invalid-target` [test]: Reject references with an empty file or declaration component, an undiscovered file, a missing declaration, or multiple declarations at the target path; report the offending reference rather than choosing a target.
> - Criterion `blossom-path` [test]: Let `Configuration` blossom into `Foo`, then `Foo` into `Bar`. Resolve `spec/configuration.bloom:Configuration.Foo.Bar` to the final declaration even when both products have no source location.

> **`A-incoming-links`**: **Links preserve their source and content and are validated by their target**
> Property: A `{bloom:link}` directive accepts a declaration reference in [shorthand or fenced form](#link-directives). Shorthand supplies empty options and an empty body. Bloom resolves the target and passes the owning outline node’s `NodeId`, options, and body to that declaration’s `validate-link` method during loading. Ownership follows [Source ownership](#source-ownership), excluding the link directive’s own block and descendants. The target interprets the options and body and can inspect the source through the host context. Rejection is a loading error with the directive’s source location and the validator’s explanation. Acceptance does not establish a criterion.
> Authority: `R-declaration-links`
> - Criterion `shorthand` [test]: In a source comment and in Markdown, replace a standalone `` {bloom:link}`foo` `` with an empty colon fence and then an empty backtick fence targeting `foo`. Check one call per version with the same owner, target, empty options and empty body. Repeat with an explicit file path and verify that the next line is outside the shorthand.
> - Criterion `invalid-link` [test]: Reject an empty reference, an unterminated shorthand, and a fenced link without a target. Report the source location. For both forms reject unresolved or ambiguous references before calling any validator. Ignore literal examples in code and strings.
> - Criterion `comment-owner` [test]: Put fenced links on sibling Rust items, including a derive attribute between a comment and its item. With both `//` and `///` wrappers, pass the respective item NodeIds. Report an error if no owner exists instead of choosing a nearby item.
> - Criterion `markdown-owner` [test]: Place a link directly in a Markdown section and another inside an existing colon-fenced container. Pass the enclosing section and container respectively, never the link block or paragraphs in its body. A link in a sibling section stays owned by that section. Preserve the outline provider’s file-root owner where applicable.
> - Criterion `fenced-content` [test]: Read equivalent colon- and backtick-fenced links in Markdown and Rust comments. Pass identical options and body text to the same target, preserving multiline body indentation after wrapper removal. Empty options and body become an empty list and string. Report missing or mismatched closers and malformed option lines at their source locations.
> - Criterion `literal-body` [test]: Put apparent Bloom declarations and nested directives in a link body, and apparent links in ordinary code examples or Rust strings. The body remains input to its target; examples and strings create no links or declarations.
> - Criterion `link-validation` [test]: Give two declarations of the same kind different contents and validators whose decisions depend on those contents, the source node, options, and body. Observe the appropriate acceptance or rejection for each. Propagate rejection explanations; an unresolved target or failed validator call prevents successful loading. No static tag list substitutes for the method.
> - Criterion `verification-boundary` [test]: Load a struct declaration with zero implementing links and then with two individually valid implementing links. Loading succeeds in both cases, but correspondence verification fails. A valid link with option `tag: test` does not itself satisfy a requirement.

> **`A-declaration-lookup`**: **Project lookup distinguishes unique resolution from all matching declarations**
> Property: `resolve-bloom-declaration-path` accepts explicit file-and-declaration references or a bare name and returns one host-owned declaration view, or an error for no match or ambiguity. `find-declarations-named` returns all declarations with that name across configured project sources, including nested buds. Results do not depend on file discovery order. See [Writing a reference](#writing-a-reference).
> Authority: `R-declaration-links`; `R-flora-vocabulary`
> - Criterion `unique-name` [test]: Resolve a bare name with zero, one, and two matches, including matches in different files and beneath different parents. Obtain missing, success, and ambiguity respectively without preferring the current file.
> - Criterion `all-matches` [test]: Search a name shared by a root in one file and a descendant of an anonymous declaration in another. Starting from the project roots, obtain both identities exactly once in either file discovery order. An absent name yields an empty list. Resolve an explicit path despite another same-named declaration elsewhere.
> - Criterion `complete-index` [test]: Resolve an authority declared later and in a later-discovered file against the completed index. An unfinished index reports unavailability instead of a definitive missing result.

## Writing a reference

A bare name such as `R-foo-bar` resolves only when exactly one declaration in the project has that name. To choose a particular declaration, write the path from the workspace root, keep the file extension, then add a colon and the declaration's name:

```text
spec/configuration.bloom:Configuration
spec/configuration/Configuration.rs:Configuration
```

The first declaration component is the authored root declaration’s name, as exposed by its kind. Bloom names and declaration-path components match `[A-Za-z_][A-Za-z0-9_-]*`. Dots separate components; escaping does not make forbidden name characters valid.

The file can be a `.bloom` source or a Markdown or Rust file containing Bloom declarations. It must be part of the discovered project sources. Paths default to the workspace root even inside a nested manifest. A leading `./` or `../` explicitly selects the referring file’s directory as the base. The same rule applies to named-list destinations. Use `/` as the directory separator on every platform, including Windows. There are no namespace roots or prefix-stripping rules.

Backslash escapes whatever character follows it. Write `\:` for a literal colon and `\\` for a literal backslash. Split at unescaped separators before discarding escapes. An empty component or a backslash with no following character is an error.

```text
spec/config\:v2.bloom:Configuration
spec/configuration.bloom:Configuration.Foo
./configuration.bloom:Configuration.Foo.Bar
```

The second example selects the blossom `Foo` of `Configuration`. The third uses a file-relative path and selects `Bar` beneath `Foo`. Each blossoming step adds a component to the parent's path. These components come from the blossom rule; a product need not have source text or a declaration name to have an address. [Kinds and flora](flora.md#blossoming) explains the stability and uniqueness requirements.

## Link directives

Prefer the shorthand when there are no options or body. Put the reference between backticks immediately after `{bloom:link}`. These comments are equivalent when attached to the same item.

```rust
// {bloom:link}`foo`
```

```rust
// :::{bloom:link} foo
// :::
```

Use the declaration reference as the argument of a fenced `{bloom:link}` directive. Colon and backtick fences are equivalent for Bloom directives; [Parsing Bloom](parsing.md#directive-fences) defines their boundaries. Options are initial `:key: value` lines. A blank line separates options from the body. With no options, the body can start on the following line. Option names match `[A-Za-z_][A-Za-z0-9_-]*`; the value is the rest of the option line after the second colon and at most one separating space. Keys and values are strings; Bloom preserves their order and repeated keys for target validation. No options produces an empty list, and no body produces an empty string. This initial syntax does not require inline attributes or YAML option blocks.

```rust
// {bloom:link}`spec/configuration.bloom:Configuration`
pub struct Configuration {
    pub telemetry: bool,
}
```

The Rust struct kind treats this empty-options, empty-body link as implementation correspondence. Other kinds can interpret their links differently. A kind can use a `tag` option to identify a test, alongside other metadata and explanatory text:

````rust
// ```{bloom:link} spec/configuration.bloom:config
// :tag: test
// :covers: persistence
//
// Exercises saving settings and loading them after a restart.
// ```
#[test]
fn configuration_survives_restart() {
    // Exercise persistence across a restart.
}
````

The source is the test function’s outline node; the target is the `config` declaration. `tag` is an option interpreted by that target, not a globally registered link type. Bloom expands addressable blossoms before resolving references to them. It then calls `validate-link` on the target instance. The host supplies access to the source node so validation can check its kind or contents. A validator may reject unknown options or inappropriate source nodes. Criterion checks assess what valid associations establish and whether the collection of links supplies enough support.

## Source ownership

In Markdown, a link uses the nearest enclosing outline container outside its own directive block. Existing sections and colon-fenced blocks can supply that owner. A link’s body and any nodes the Markdown provider creates within it do not become its source. For example, this links the `Configuration storage` section:

```text
# Configuration storage

Settings are saved whenever the user changes them.

:::{bloom:link} spec/configuration.bloom:config
:tag: explanation

This section describes when persistence occurs.
:::
```

In Rust, the source language’s comment attachment identifies the owning item, including when attributes intervene. Link directives use the same consecutive `//` or `///` comment extraction and source mapping as [declaration sections](parsing.md#writing-declarations-in-rust-comments). A directive must close within its comment run. Source text inside strings is not scanned as comments.

Bloom uses the selector model from trust-but-verify. [Flora providers](component.md#A-outline-providers) supply the outline structure through WebAssembly. It does not define new `{outline}` or `{linked}` directives. A link’s body is input to validation, distinct from the source artifact’s content. The `{bloom}` directive introduces declarations; a `{bloom:link}` body is not recursively scanned for declarations or links.

## Two kinds of node

A declaration node carries its kind, criteria, link validation, and presentation. It can have a source location, but a synthesized declaration need not. An outline node identifies an artifact item by its source path and a language-specific selector. The host supplies its graph `NodeId` to link validation; Bloom does not manufacture outline selectors for declarations.

An embedded declaration and its surrounding Rust item remain distinct nodes even though they occur in the same file. The [verification graph](verification.md) contains both categories and links between them. Declaration-to-declaration relationships returned by a kind’s analysis remain labeled outgoing links, separate from these incoming artifact links.

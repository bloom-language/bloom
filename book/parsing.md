# Parsing Bloom

Bloom reads declarations from standalone `.bloom` files, Markdown sections, and Rust comment sections. This chapter defines their boundaries and how Bloom selects a declaration kind. [Project configuration](configuration-and-build.md) determines which files and flora participate.

> **`A-declaration-paragraph`**: **Each declaration paragraph has a fixed extent and exactly one complete reading**
> Property: For bare declarations in a `.bloom` file and inside an unqualified `:::{bloom}` section in Markdown or Rust comments, Bloom groups declaration lines by the [outer grammar](#finding-declaration-paragraphs). End of input or the section’s closing `:::` ends the final paragraph. Each declaration paragraph must parse in full as one declaration of one applicable kind.
> Authority: `R-project-sources`; `R-markdown-specification`
> - Criterion `extent` [test]: Place two one-line structs on adjacent lines and report extra input after the first declaration. Separate them with a blank line and obtain two declarations. Insert a blank line inside a nested delimiter group and keep the enclosing declaration together.
> - Criterion `indented-continuation` [test]: In the example below, keep `def method()` in the paragraph beginning with `class Bar:` across the blank line. Start a new paragraph at the following `fn foo()`. Indent the whole example uniformly and check that the same paragraph boundaries result.
> - Criterion `balance` [test]: Reject a mismatched closer such as `([)]`, a stray closer, and an unfinished group. Ignore delimiters inside the literal forms listed below and inside line comments. Preserve the original source for the kind grammar.
> - Criterion `comment-extent` [test]: Open a group with `{ // } "` and close it on the next line. For each literal form that can contain `//`, place `//` inside the literal and the group's closing `}` after the literal on the same line. In every case, match the opening brace to the closing brace outside the comment or literal.
> - Criterion `literal-extent` [test]: Put a blank line and a stray brace in each multiline literal form. A shorter quote run or an insufficient raw-string hash terminator keeps the literal open. Report an unterminated literal at end of input. Recognize a character literal beside a lifetime without consuming the latter as a string.
> - Criterion `unique-reading` [test]: Accept a paragraph recognized in full by exactly one candidate. Report an error when none recognizes it and ambiguity when two flora recognize it. Narrow the same ambiguous paragraph to one of those flora and check its resulting kind.
> - Criterion `unqualified-section` [test]: Repeat the adjacent-line and blank-line cases inside an unqualified section. In a second section, separate a Rust declaration and a Mermaid declaration by a blank line and infer the kind of each independently.

## Finding declaration paragraphs

The core flora defines `#core.top-level`. A kind opts into discovery by supporting this context. A standalone file uses the same paragraph cover grammar as an embedded list, with candidates supplied by the top-level context. A selector narrows those candidates. It cannot load an absent flora.

Bloom’s outer grammar groups `()`, `[]`, and `{}` in matching, properly nested pairs. Blank lines inside a group or a multiline literal belong to that group or literal. Elsewhere, after one or more blank lines, compare the next nonblank line with the first line of the current paragraph. A more deeply indented line continues that paragraph. A line at the same or lesser indentation starts a new one. A Bloom directive and its matching closing fence also form a group. Blank lines in its body are handled within the directive. A `:::` line inside a multiline literal remains part of the literal. The original text, including indentation, is passed to the kind parser.

```text
#[derive(Foo)]
struct Bar {
    first: String,

    second: String,
}

struct Baz {}
```

The attribute and `Bar` occupy one paragraph. The blank line between fields is inside the struct’s braces. The blank line after the closing brace starts a new paragraph for `Baz`.

The outer grammar treats these forms as opaque while matching delimiters:

| Form | Example or closing rule |
| --- | --- |
| Double-quoted string | `"a \"}\" here"` (a backslash can escape a quote) |
| Rust character literal | `'{'` or `'\n'` |
| Long double-quoted string | Three or more double quotes, closed by a run of the same length |
| Rust-style raw string | `r##"a } and a single hash terminator: "#"##` |
| Inline verbatim text | A single backtick on each side |
| Verbatim block | Three or more backticks, closed by a run of the same length |
| Colon fence inside a braced group | A pair of lines containing `:::` as the first non-whitespace text, optionally followed by whitespace and a `//` comment |
| Intent | Two or more single quotes, closed by a run of the same length |

Outside a literal, `//` begins a comment that extends to the end of the line. This includes `///` doc comments. Bloom skips the comment text when matching delimiters, so a brace or quote in a comment has no effect on the next line. Inside any literal above, `//` is literal text. For example, in `{ "https://example.org" }` the final brace closes the group.

A lone apostrophe can introduce a Rust lifetime such as `'a`. General single-quoted strings have no quoting role in the outer grammar. Authors can enclose text that depends on another language’s quoting conventions in a verbatim block.

### Examples of declaration boundaries

This `.bloom` source should yield three top-level declarations. Read each `foo` independently for this parsing example.

```text
fn foo() {
  flowchart {
    // ... mermaid goes here ...
  }
}

class Bar:
  // this is contained in the above
  // as is this

  def method():
    flowchart {
      // .. mermaid goes here too ..
    }

fn foo() {
  unbalanced {
      ::: // begin verbatim text
      foo --} bar
      or [22,00) interval
      ::: // end verbatim text
  }
}
```

1. The first function contains one Mermaid flowchart. For this to work, the `flowchart` kind supports the core `#code` context accepted by the Rust function body.
2. `Bar` contains both comment lines and one method. The method contains the second flowchart. The blank line before `def` belongs to the class, while the blank line before the next `fn` separates declarations. The reference indentation is that of `class Bar:`. The method is deeper than the class header even though it lines up with the preceding comments.
3. The final function contains one `unbalanced` item. Inside its braces, the first bare `:::` line opens a verbatim region. Bloom passes `foo --} bar` and `or [22,00) interval` through to the kind grammar. Brace matching resumes after the closing fence, with both the item and function braces still open.

## Quoted intent

In a grammar position that admits intent, matching runs of two or more single quotes delimit the expression. Both `'' this is an intent ''` and `Foo<''this is an intent too''>` use the two-apostrophe form. Paragraph grouping passes the source through to the kind grammar.

## Writing declarations in Bloom files

> **`A-standalone-declarations`**: **A `.bloom` file can mix bare declarations and Bloom directives, with comments and documentation**
> Property: A `.bloom` file starts in Bloom paragraph mode. Bare declarations use the flora available to the file. A directive must select a flora or a kind and uses the same grammar and closing line as its Markdown counterpart. An unqualified `:::{bloom}` opener in a `.bloom` file is an error. Line comments start with `//` and run to the end of the line. Doc comments start with `///` and must immediately precede the declaration they document.
> Authority: `R-project-sources`
> - Criterion `flora-selector` [test]: Discover a standalone file containing `:::{bloom} mermaid` around `flowchart { start --> finish }` with both Demo and Mermaid selected. Obtain only `mermaid.flowchart`. Remove Mermaid from the manifest while leaving Demo available. Report the unknown flora at the directive without accepting Demo’s reading. Repeat with a nonexistent flora name. Check that the selector ends at the closing fence.
> - Criterion `mixed-declarations` [test]: Read the example below and find `Foo`, `Bar`, and `Baz` exactly once. Exercise both selector forms in a standalone file and obtain the same declarations as in Markdown. Reject the unqualified opener in the standalone file. After the closing `:::`, read a bare declaration from another available flora.
> - Criterion `comments` [test]: Read the trailing comment on `Foo` and check that only `Bar` and `Baz` have documentation, each with its own doc text. Report an unattached doc comment at end of file or immediately before a directive’s closing line.
> - Criterion `rust-attribute` [test]: Read a bare `#[derive(Serialize)]` followed on the next line by `struct Bar { }`. Pass both lines to the Rust flora as one paragraph with the attribute intact.

```text
struct Foo { } // from Rust flora

/// Doc comment
struct Bar { }

:::{bloom} rust
/// ... Doc comment ...
struct Baz {}
:::
```

`Foo` and `Bar` rely on kind inference. Inside the directive, only the Rust flora’s kinds are candidates for `Baz`. The `///` lines document the declarations immediately following them.

## Directive fences

For a link without options or a body, prefer the [single-line shorthand](references.md#link-directives). The following rules apply to fences.

Bloom recognizes `{bloom}` and `{bloom:link}` directives with either three or more colons or three or more backticks at the start of a block line, after any source wrapper has been removed. The argument follows the closing brace on that line. A closing line uses the same character at least as many times as the opener, followed only by whitespace. A wrong-character line does not close the directive, and an unclosed directive is an error. Enclosing Markdown containers can use longer fences. Ordinary code fences remain literal; recognizing a Bloom directive does not scan other code examples for directives.

The two fence forms give Bloom the same directive argument and body. The Markdown provider recognizes both forms even when the enclosing grammar treats a backtick body as literal. Link source ownership skips the directive’s own block and any descendants, as defined in [References and links](references.md#source-ownership).

Bloom declaration sections still cannot nest within one another. A link body is opaque to directive discovery and declaration parsing; its target interprets it. In item lists and standalone sources, the same fence forms apply to permitted Bloom declaration directives. The bare colon-fenced verbatim regions described above remain a separate grammar feature.

## Writing declarations in Markdown

> **`A-markdown-declarations`**: **Authors can embed a declaration in Markdown and choose how precisely to select its grammar**
> Property: A Bloom directive uses a colon or backtick fence as defined in [Directive fences](#directive-fences), with `{bloom}` on its opening line. Its optional selector follows the closing brace on the opening line. An optional `:in destination` follows the selector on that line and contributes the section to a named declaration list; it is a host directive option, not part of the selector or body. In Markdown, an unqualified opener enters Bloom paragraph mode. With either selector, the flora’s grammar reads the section body as a sequence and determines declaration boundaries. A `flora` selector admits that flora’s kinds. A `flora.kind` selector restricts the sequence to the named kind. Bloom declaration directives cannot nest within one another. This restriction does not prohibit a Bloom section inside an enclosing Markdown container.
> Authority: `R-markdown-specification`
> - Criterion `list-contribution` [test]: Read a selected section with `:in` under colon and backtick fences in Markdown, standalone Bloom sources, and Rust comments. Preserve the body and original locations, resolve its named list, and append its declarations only to that owner. Reject a missing destination or repeated `:in` option.
> - Criterion `selector-scope` [test]: Read the same uniquely recognizable WIT declaration under `:::{bloom}`, `:::{bloom} wasm`, and `:::{bloom} wasm.wit`. All three yield the same named declaration of the Wasm flora’s `wit` kind. When two flora recognize the same input, selecting one flora restricts the candidates to its kinds. An explicit kind selector uses only that grammar.
> - Criterion `sequence` [test]: Put `struct Foo { }` and `struct Bar { }` on adjacent lines. In Markdown with `:::{bloom}`, report extra input in the paragraph. With either `:::{bloom} rust` or `:::{bloom} rust.struct`, parse both declarations on adjacent lines. Insert a blank line and obtain both declarations in all three forms. Append a token that cannot start another declaration and report an error at that token.
> - Criterion `nested-directive` [test]: In each permitted section form in Markdown and `.bloom` files, report an error at a nested Bloom directive opener. Accept two successive sections when the first closes before the second opens.
> - Criterion `fence-forms` [test]: Read the same declarations using colon and backtick directives, including within a longer enclosing Markdown colon container. Obtain the same kinds, contents, and original source locations. Ignore apparent directives inside ordinary code examples and link bodies. Reject a missing closer or a closer of the wrong fence character.
> - Criterion `surrounding-prose` [test]: Change the rationale before a directive while keeping its body fixed. The resulting declaration and its criteria stay the same. Change a quoted intent inside the body and check that the kind receives the revised intent.

| Opening line | How Bloom reads the body |
| --- | --- |
| `:::{bloom}` | Enter Bloom paragraphs from Markdown. Infer each paragraph’s kind across the available flora. |
| `:::{bloom} flora` | Read a sequence with the named flora’s grammar, allowing any of its kinds. |
| `:::{bloom} flora.kind` | Read a sequence using the named kind’s grammar. |

The surrounding Markdown gives the design its color. Authors can explain why a choice matters, who depends on it, or which alternative they considered. Inside a declaration, quoted intent occupies a grammar position and contributes to what the verifier assesses. See [Bloom’s own component interface expressed in Markdown](wasm.md).


## Writing declarations in Rust comments

Bloom sections can live beside implementation code, including in Rust doc comments. The comment prefix wraps the same directive syntax used in Markdown.

> **`A-rust-comment-declarations`**: **Rust line comments can contain Bloom sections**
> Property: In a `.rs` file, Bloom reads sections attached to a following Rust item from consecutive comment-only lines introduced by `//` or `///`. After removing each line’s leading indentation, comment prefix, and at most one following space, it interprets Bloom openers, selectors, bodies, and closing lines as in Markdown. It preserves the remaining indentation and maps declaration locations back to the Rust source. Only actual Rust line comments are eligible. A section must close within its consecutive run of comment lines.
> Authority: `R-project-sources`
> - Criterion `comment-forms` [test]: Embed the same declaration using both colon and backtick fences under `//` and `///`, with each of the unqualified, flora, and kind selectors. Obtain the same declaration as from the corresponding Markdown section. Also accept a section whose lines mix the two supported prefixes.
> - Criterion `attachment` [test]: Attach an ordinary comment run immediately preceding an item. Separate it from the item by a blank line and reject a Bloom directive at its opener, even if a separate comment immediately precedes the item. Repeat with an intervening statement and at end of file. Accept blank lines between an outer doc comment or attribute, an ordinary comment section, and the item.
> - Criterion `body-preservation` [test]: Indent a comment block inside a Rust module and include nested declaration indentation, a comment-only blank line, and a Bloom `//` comment after the Rust comment prefix. Check that prefix removal preserves the declaration body and paragraph boundaries. Repeat with LF and CRLF line endings.
> - Criterion `lexical-scope` [test]: Put apparent comment sections inside ordinary strings, multiline raw strings, and block comments. Discover none of them. Ignore ordinary Rust code and comment prose outside Bloom sections; discover two successive complete sections exactly once each.
> - Criterion `section-boundary` [test]: Interrupt an open section with Rust code, a physically blank line without a comment prefix, or end of file. Report an unclosed section rather than joining separate comment runs. Reject a nested Bloom opener using the same rule as Markdown.
> - Criterion `source-location` [test]: Introduce an invalid declaration token in an indented doc-comment section and check that its diagnostic identifies the token’s line and column in the original `.rs` file.

For example, a Rust source file can contain:

```rust,ignore
/// A character's inventory representation can evolve.
///
/// :::{bloom} rust.struct
/// struct Character {
///     name: String,
///     ''data to store the inventory'',
/// }
/// :::
struct Character { name: String }
```

The first outer doc comment or outer attribute such as `#[derive(Debug)]` starts the item. Ordinary comments between that point and the item belong to it even across blank lines. Before that point, only the contiguous group of comment lines immediately above the item attaches. A physically blank line breaks this group. A line containing just `//` keeps it together.

Bloom reports a directive in a standalone comment at its opener. It never assigns the declaration to the enclosing function or file.

Replacing the outer `///` prefixes with `//` gives an ordinary-comment section with the same declaration. A blank line inside a section still needs its comment prefix. Comment prose outside sections is not a Bloom declaration.

This source form supports comment-only `//` and `///` lines; trailing comments after Rust code, `//!`, block comments, and `#[doc = ...]` attributes are not declaration sources. It does not restrict declarations to Rust kinds: the enclosing `Bloom.toml` selects the available flora as usual. Placement in a doc comment does not by itself establish correspondence with the documented Rust item; the declaration’s kind still determines how its subject is identified.

## Markdown grammar positions

The grammar vocabulary's [`:markdown` construct](grammar.md#A-markdown-grammar) accepts one line or a framed block with common indentation removed. A qualified Markdown-bodied section such as an Anchorbook record uses its explicit fence extent and can parse `:markdown*` without balancing braces in ordinary prose. This does not make arbitrary bare Markdown a Bloom declaration. Recognition of Markdown blocks within the outer cover grammar for bare declarations must preserve the independence of paragraph segmentation; the exact integration is recorded as an open grammar-boundary question in the roadmap.

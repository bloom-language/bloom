# Kinds and flora

A **flora** extends Bloom with vocabulary for specifying a system. A project can use the Rust flora for code, the Mermaid flora for diagrams, and its own flora for concepts specific to the project. Building and providing your own flora is part of using Bloom: a workflow engine could define `workflow` and `step` declarations, with checks and presentation suited to those concepts.

Each declaration has a **kind**[^declaration-kind] supplied by a flora. In `struct Configuration`, the kind is `rust.struct` and the declaration’s name is `Configuration`. In a braced `req config` declaration, the core flora supplies the `spec-requirement` kind and the declaration’s name is `config`. A kind determines syntax, relationships, verification criteria, and how its declarations are presented.

A flora is a WebAssembly component, typically written in Rust. Bloom includes the [core flora](core.md) in every project. Authors select additional registry or local flora in [`Bloom.toml`](configuration-and-build.md). Flora use the same [component interface](component.md), so a project can add vocabulary without modifying the Bloom executable.

> **`A-declaration-kind`**: **Every declaration in a program has one kind**
> Property: A Bloom program consists of declarations. Each declaration has exactly one kind supplied by a flora. Several declarations may share a kind. Each declaration exposes an optional name determined by its kind.
> Authority: `R-flora-vocabulary`
> - Criterion `membership` [test]: Read a program with three distinct declarations, two of one kind and one of another. Enumerating the program yields exactly those declarations, each associated with its expected kind.
> - Criterion `optional-name` [test]: Ask `struct Character` for its name and obtain `Character`. Ask two anonymous flowcharts in the same function for their names and obtain no name for either. Enumerating the program still yields two distinct flowchart declarations.

> **`A-flora-kinds`**: **A WebAssembly flora supplies the syntax and verification vocabulary for its kinds**
> Property: A flora is a WebAssembly component that declares contexts and kinds. For each kind it supplies a name, a list of references to declared contexts, a grammar in Bloom’s JSON dialect, incoming-link validation, labeled links to other declarations, validation criteria, and presentation of declaration instances.
> Authority: `R-flora-vocabulary`; `R-declaration-presentation`; `R-declaration-links`
> - Criterion `core-flora` [test]: With no optional flora loaded, resolve `#code` to its declaration in the core flora. Load another flora and check that its kind can reference that same context.
> - Criterion `grammar` [test]: Load a WebAssembly flora supplying two named kinds with distinct grammars. For each name, parse an example unique to that kind and check its expected syntax tree.
> - Criterion `tag-references` [test]: Give a kind one reference to a context declared by its own flora and another to a context declared by a second flora. Check that each resolves to its declaration and that a reference to an undeclared context fails to resolve.
> - Criterion `incoming-links` [test]: Instantiate kinds with different link-validation rules and submit the same source, options, and body to each. Observe their respective decisions independently of their paragraph-list contexts.
> - Criterion `links-and-criteria` [test]: Give the two kinds different link labels and criteria. For a declaration of each, check that Bloom obtains the labels and criteria specified for that kind.

> **`A-flora-grammar-dialect`**: **Flora components express item lists inline in their grammar JSON**
> Property: Every flora supplies each kind’s grammar through the common component interface as JSON in Bloom’s dialect of Tree-sitter’s `grammar.json`. A `SYMBOL` name beginning with `paragraphs[` denotes an item list selecting exactly one context. Bloom resolves its single context reference against declared contexts and binds the reference to a list of declaration paragraphs during composition. Ordinary symbol references and literal strings retain their Tree-sitter meaning.
> Authority: `D-flora-grammar-format`
> - Criterion `composition` [test]: Load independently built components through the same interface. In the first component’s grammar, use an item-list symbol for the core `code` context. Parse a quoted intent and an item of a matching kind supplied by the second component in that position. Exclude a kind that does not support the context.
> - Criterion `symbol-scope` [test]: Compose a grammar containing an ordinary named rule, an item-list symbol, and a `STRING` whose value is the same spelling as that symbol. Parse examples exercising each position and check that the string matches its literal text.
> - Criterion `invalid-reference` [test]: Compose grammars with a malformed context reference, an undeclared context, and an unsupported `any` or `all` expression. Check that composition reports the offending reference in each case.

> **`A-blossoming`**: **A kind can define how its declarations blossom into declarations of other kinds**
> Property: Blossoming applies the source kind's desugaring rule to an individual declaration to produce declarations of other kinds. A kind may omit the rule entirely. Bloom retains the source and every intermediate declaration and continues blossoming until it reaches a fixed point: applying the rules to the accumulated declarations adds no new declaration. Addressable products carry stable child components unique beneath their parent; those components extend the parent’s [declaration path](references.md#writing-a-reference) independently of optional names or source locations.
> Authority: `R-blossoming`
> - Criterion `blossom` [test]: Give a kind a rule that produces declarations of two other kinds. Apply the rule to two inputs with different contents and check the resulting kinds and contents against the expected declarations for each input.
> - Criterion `coexisting-forms` [test]: Let A blossom into B and C, and B into D. After both rules have run, inspect the same program and find all four declarations with their respective kinds and contents.
> - Criterion `fixed-point` [test]: Start with A alone and rules under which A yields B and B yields C. Run blossoming to completion and check that the declaration set is exactly A, B, and C. Run it again on that set and check that the set stays the same.
> - Criterion `synthetic-declaration` [test]: Have A supply B’s kind path and a synthesized input tree without authored source text. Obtain a handle to B from the host, inspect B, and run its criterion on that instance.
> - Criterion `child-addresses` [test]: Have a source declaration blossom into two products with distinct components, including an anonymous product without source text. Resolve both child paths. Blossom one child again and resolve its dotted descendant path. Repeating expansion preserves these addresses and adds no duplicate nodes.
> - Criterion `child-collision` [test]: Return two products with the same component beneath one parent and report an address collision; allow the same component beneath distinct parents.
> - Criterion `optional-rule` [test]: Load a flora that supplies a kind with no blossom rule and parse a declaration of that kind.

> **`A-itemlist-context`**: **Every item list admits intent expressions and kinds supporting its selected context**
> Property: A kind's grammar can reference the special nonterminal `paragraphs[#context]`. The enclosing grammar supplies any surrounding punctuation. The list begins with a line ending, optionally preceded by horizontal whitespace and a `//` comment. The first content line establishes the list indentation. Each item can be a quoted intent expression or a declaration of any kind supporting the selected context, regardless of which flora supplies it. Intent expressions are admitted for every selected context. Embedded declarations retain their selected kind and parse tree until the enclosing declaration instantiates them as buds with the required context values. An item list can contain a Bloom directive whose selector narrows the kinds supporting that context.
> Authority: `R-cross-flora-contexts`
> - Criterion `context-values` [test]: Parse the same embedded declaration in two enclosing functions without invoking child instantiation. Have each parent create its buds with its own identity and context values; observe the selected child kind receiving the correct function identity in each case, including when the context and child kind belong to different flora.
> - Criterion `cross-flora` [test]: Define `paragraphs[#rustitem]` in one flora. Parse a list containing an item from that flora and an item from another flora, both supporting `#rustitem`, using each kind's own syntax. In the same context, reject an otherwise well-formed item whose kind does not support the context.
> - Criterion `intent-items` [test]: With no kind matching a list’s context, parse a quoted intent expression in that list. With a matching kind available, parse a list containing both an intent expression and a matching declaration.
> - Criterion `opening-line` [test]: With both LF and CRLF, parse the same first intent after a bare `{`, after `{` with trailing whitespace, and after `{ // }`. The brace in the comment leaves the list open. Reject an intent or closing `}` on the opening line outside a comment.
> - Criterion `list-extent` [test]: Embed the same two blank-line-separated intents between braces, between brackets, and after a colon. Leave the matching closer for the enclosing grammar in the first two cases. In the colon case, place a dedented declaration immediately after the second intent and read it outside the list.
> - Criterion `recursive-paragraphs` [test]: Give a function body two paragraphs, an intent containing a literal `}` and a declaration supporting the context with its own braced list. Check that the outer parse yields one function, the body yields two items, and the nested items are parsed using their own selected context. Report an error for a paragraph with zero or multiple applicable readings.
> - Criterion `item-list-directive` [test]: With both colon and backtick directive fences in the function body below, accept `steps.step` when it supports `#code` and report an error when it does not support that context. After the matching closing fence, accept a bare item from a different flora supporting `#code`.
> - Criterion `single-tag` [test]: For `paragraphs[#rustitem]`, admit a kind supporting `#rustitem` alongside other contexts, and reject a kind supporting only unrelated contexts. Reject `any` and `all` expressions as invalid list references.

> **`A-list-contributions`**: **Named declaration lists collect contributions as children of their owner**
> Property: Any declaration list can end with `…id…`, defining a file-local list name unique within that file. A Bloom directive's `:in` option appends its declarations to that list. Inline items precede contributions; contributions are ordered lexically by normalized workspace-relative source path, then by source position within each file. Contributed declarations support the destination context and are instantiated as buds of its owning declaration with that owner's context values. Their addresses extend the owner's declaration path, while diagnostics retain their original source locations. See [Extending a declaration list](#extending-a-declaration-list).
> Authority: `R-markdown-specification`; `R-cross-flora-contexts`; `D-declaration-addresses`
> - Criterion `definition` [test]: Name an empty list and a list with inline items, including lists in unrelated flora. Reject a marker before another inline item, an invalid name, and two definitions of the same list name in one file. Permit the same name in different files.
> - Criterion `destination` [test]: Resolve bare local names and qualified destinations with workspace-relative and explicit file-relative paths. Reject a missing file or list and a declaration address used where a list name is required.
> - Criterion `assembly-order` [test]: Contribute from files discovered in different orders, with multiple sections per file. Obtain inline items first, then each contribution exactly once in lexical normalized-path order and source order within a file.
> - Criterion `context-and-parent` [test]: Contribute compatible and incompatible kinds from another file. Accept only kinds supporting the destination context; instantiate accepted children with the destination owner and its context values, not the surrounding declaration or outline at the contribution site.
> - Criterion `address-and-source` [test]: Contribute a named child to `spec/rust.md:rust` from another file and resolve it only as a child of that owner. Move the contribution to a different file and preserve its declaration address while updating its diagnostic source. Reject colliding child address components beneath the same owner.

For each kind, a flora provides:

- A **name** for the kind of declaration.
- A **list of context references** that grammars can use to select this kind in an item list.
- A **grammar** in Bloom’s JSON dialect for its syntax.
- **Incoming-link validation** on each declaration instance, interpreting the source node, options, and body. Link options are separate from paragraph-list contexts.
- **Labeled links** that declarations of this kind can have to other declarations. The label expresses the relationship.
- **Validation criteria** for declarations of this kind. The flora author can define a criterion in Rust.
- **Presentation** of each declaration as Markdown or HTML, with any styles or scripts the surrounding page needs. [Presenting declarations](presentation.md) defines this interface.

For instance, the Rust flora supplies the grammar for a `struct` declaration, including the positions where an author can describe a field in prose. It also defines how that description affects verification.

## Flora vocabulary

Bloom uses five flora. Core supplies shared contexts such as `function-body`, flora specifications, `declaration-kind`, grammar declarations and their terminal/nonterminal buds, and the general prose obligation `req`. Rust begins with structs, enums, and functions. Anchorbook supplies anchors, requirements, and decisions. Mermaid supplies flowcharts and sequence diagrams. Wasm supplies WIT declarations. Core `req` and Anchorbook `requirement` remain distinct: the former states an obligation, while the latter is an authority record cited by anchors.

`declaration-kind` is the author-facing spelling for a specification of a kind; the component API still calls the runtime resource `kind`. A kind can describe its child kinds through a `buds` declaration list. This hierarchy uses ordinary declarations and buds, with no special module or subflora mechanism. The flora's WIT exports supply the runtime vocabulary; the specification constrains that implementation.

## Building your own flora

Start with the declarations that authors need to write and the questions that verification should answer. Supply their grammars, instantiate declarations from Bloom’s selected parses, and implement analysis, checking, and presentation on those instances. The [component interface](component.md) defines the methods, and [flora builds](configuration-and-build.md#resolving-and-building-the-components) describes selecting and building a local Cargo package.

Contexts let independently developed flora compose. A custom step kind can support the core `#code` context and appear inside a Rust function’s body without changing the Rust flora. Each flora can declare its own contexts; kind references identify the flora that owns each context.

## Extending a declaration list

A declaration list can end with a named extension point. The marker uses the Unicode ellipsis character on each side of its name:

```text
flora rust {
    …rust-declarations…
}
```

In another passage, append declarations with a Bloom directive option on the opening line:

```text
:::{bloom} core.declaration-kind :in spec/rust.md:rust-declarations
declaration-kind struct {
    …
}
:::
```

Here `core.kind` selects the grammar and `:in` selects the destination list. The core flora vocabulary in this example is developed in [Core requirements](core.md). A bare `:in rust-declarations` names a list in the current file. Qualified destinations follow the [reference path rules](references.md#writing-a-reference). List names use `[A-Za-z_][A-Za-z0-9_-]*` and are unique within their defining file, independently of declaration names.

Bloom gathers contributions before instantiating the owning declaration. Its selected parse includes the completed list, preserving each child's selected kind and original source span. The owner constructs the children as buds with the destination context values. Inline items come first. Contributions follow in case-sensitive lexical order of normalized workspace-relative paths using `/`, with `.` and `..` resolved, and source order within each file. Filesystem discovery order does not affect the result.

A child named `struct` contributed to `spec/rust.md:rust` is addressed as `spec/rust.md:rust.struct`, regardless of where its text appears. Moving its text may change list order but does not change its parent or address. A contribution does not also introduce a root declaration in its source file.

## Blossoming

A kind can optionally define how its declarations *blossom*. To blossom a declaration is to desugar it into declarations of other kinds. The flora author defines the rule on the source kind, and the contents of an individual declaration determine what it blossoms into. A kind can supply both a blossom rule and its own [verification criteria](verification.md#verifying-blossoms).

A blossom rule supplies a child path component for each addressable product. For example, `Configuration` can produce `Foo`, addressed as `Configuration.Foo`, which can itself produce `Bar`, addressed as `Configuration.Foo.Bar`. Components remain stable when the same declaration is expanded again; two products of the same parent cannot claim the same component. A component is an address supplied by the rule, separate from the product’s optional `name()`.

## Declaration contexts

Every kind also defines an implicit context accepting exactly that kind. An explicitly declared context admits the kinds that advertise support for it. Both can be selected in a singular declaration position or a declaration list. The [grammar vocabulary](grammar.md) spells these as `:declaration(target)` and `:declarations(target)`. A singular position requires one declaration; a list retains the paragraph, intent, and extension-point rules below. A kind's implicit context does not itself add required context values.


A **context** describes the place where declarations appear and what they constrain. A declaration list selects one context; each kind declares the contexts it supports. A context definition also describes the required and optional **context values** that the enclosing declaration supplies when instantiating children. For example, a function-body context can require the identity of the function being constrained, allowing both prose requirements and flowcharts to constrain that same function.

Context identifiers include the defining flora and a local name. The definition is shared across uses; the values belong to a particular instantiation. These declaration contexts are distinct from the host's `check-context`, which provides inspection and agent operations during assessment.

Parsing an embedded declaration selects its kind and produces its parse tree without constructing the declaration. The enclosing declaration passes the selected kind path and subtree to the host with its parent identity and the values required by the list’s context. The host instantiates the child and returns a shared declaration handle for the parent’s buds. Thus grammar composition determines which kinds are eligible, while the enclosing declaration determines what its children constrain.

## Item lists

Writing `paragraphs[#context]` in a grammar introduces a context where declarations and quoted intent expressions can appear together. The enclosing grammar chooses the syntax. For example, it can use any of these sequences (shown in grammar notation):

```text
"{" paragraphs[#context] "}"
"[" paragraphs[#context] "]"
":" paragraphs[#context]
```

Each sequence puts the first item on a fresh line. Horizontal whitespace and an optional `//` comment may precede the opening line ending (LF or CRLF). Skip blank lines and ordinary comment-only lines when establishing the baseline. A `///` doc comment belongs to its declaration and counts as content.

Apply the [paragraph rule](parsing.md#finding-declaration-paragraphs) at the list baseline. A blank line followed by content at the baseline separates sibling paragraphs. More deeply indented continuation lines stay with their paragraph. At a paragraph boundary a dedent ends the list even without a blank line, leaving that line for the enclosing grammar. A matching enclosing delimiter also ends the list, and the enclosing grammar consumes it. Delimiters and indentation inside an open nested group or multiline literal remain part of the current paragraph.

Each bare paragraph must be an intent or have exactly one complete reading among the kinds supporting the selected context. A declaration can contain another such block with its own selected context. Each list selects exactly one context; kinds can advertise several contexts. To admit a broader category, give its kinds a shared context. There are no `any` or `all` context expressions.

For example, the Rust flora could declare `#rustitem` and use `paragraphs[#rustitem]` for the contents of a module. A second flora could supply a new kind and list the Rust flora's `#rustitem` context on it. Both references identify the same context declaration, so the module accepts items of that kind alongside Rust structs. For example, the proposed qualified spelling for the core flora’s `code` context gives the JSON reference `{ "type": "SYMBOL", "name": "paragraphs[#core.code]" }`. The enclosing grammar can use this reference directly. Bloom supplies the rule when it composes the loaded flora.

A paragraph list also accepts the two [qualified Bloom directive forms](parsing.md#writing-declarations-in-markdown). For example, suppose `steps.step` supports `#code` and the Rust function body places `paragraphs[#code]` between braces.

```text
fn run() { // steps to execute
    :::{bloom} steps.step
    step prepare
    :::
}
```

The closing `:::` ends the selection of `steps.step`. The closing `}` ends the function body. The rule against nesting Bloom declaration directives also applies here, so this example can appear as a bare declaration in a `.bloom` file.

[^declaration-kind]: Here, “kind” means a kind of declaration; it does not refer to Haskell’s kinds or higher-kinded types (HKT).

# Composing flora and specifying Bloom in Bloom

A Bloom declaration describes one thing. Its kind gives it a grammar, labeled links, and validation criteria. The flora packages that vocabulary as a WebAssembly component, typically authored in Rust. This split lets two declarations in the same program speak different specification languages and still become nodes in the same trust-but-verify graph.

A Rust function with a flowchart in its body motivated a way for one flora to admit syntax supplied by another. Naming all possible kinds in the Rust grammar would make the Rust flora depend on each extension. Instead, a flora declares a context, a kind references it, and an item list selects one context and admits kinds supporting it. Kinds may support multiple contexts; a shared context expresses a broader category without boolean context expressions. The always-available core flora declares `#code`, so a function body can use that context before it knows which optional flora the author will select. Core supplies an intent kind for function and requirement bodies. The Mermaid flora contributes flowchart and sequence diagram kinds. The function example specifically needs its flowchart to support `#code`.

The first explorer compiled grammar JSON on the host. We required upstream Tree-sitter so a private fork could not quietly change the meaning of examples. Once the outer scanner fixed each paragraph’s extent, a shared parser was unnecessary. Each kind can use its own language tools. The [example explorer](../inspection.md#try-an-example) now shows the declaration returned by the component. Optional grammar JSON documents the syntax. Changing the parser alone changes which examples it accepts.

Blossoming arose from wanting to express one kind through others. A source declaration can have verification criteria of its own. Discarding the source after expanding it would lose those checks. If A produces B and C, and B produces D, all four forms coexist and each is checked on its own terms. Expansion reaches a fixed point when another application adds no declarations.

The `wasm.wit` kind makes Bloom itself an interesting subject for specification. In the [self-description example](../wasm.md#bloom-describing-bloom), a named `wit flora-contract` declaration can require the `check-context` resource and leave details as intent. An annotation identifies the corresponding `.wit` file. Its exact spelling is illustrative. A possible Anchor Book flora goes one step further: an anchor could be a declaration whose authority references become graph edges. How its criteria would participate in verification is still open.

## Asking a declaration for its name

In `struct Character`, the kind is `rust.struct` and the declaration name is `Character`. In a function containing two anonymous `flowchart { … }` declarations, both diagrams have the same kind and enclosing implementation outline. Each diagram still has its own graph node. This is why the declaration resource exposes `name()` as optional and the kind supplies the answer from its syntax.

Bloom passes a context and source to each candidate and wraps the result. A candidate may be dropped with all its children. A declaration’s optional name supports lookup. Within a snapshot, resolving the same path twice should reach the same retained declaration. Anonymous declarations can be passed directly by handle.

### Passing the selected parse to a flora

Previously we passed JSON trees and later host-owned tree handles to constructors. Now the component parses once and retains whatever representation it needs. Bloom offers immutable text slices. A flora sees local byte positions, so moving a paragraph cannot change its observable starting line. Generated text has a separate origin. Preserving individual authored tokens when splicing generated text remains open.

The declaration deliberately chooses two sets of edges. A function can highlight a quoted intent without exposing it as a bud. A shorthand can expose generated functions as buds without pretending they occurred in the source. A chart used both ways has one identity. Recording every recursive call would expose discarded attempts. Following only buds would lose syntax and its diagnostics.

A missing chart endpoint illustrates recovery. The chart can still expose its first node, highlight its arrow and report the missing endpoint. The function can remain complete. This distinction keeps a complete reading preferable to a failed attempt while allowing authors to inspect alternatives when no reading succeeds.

## Enclosing outlines during verification

A context can require the enclosing implementation subject. Parents supply those values when constructing children; a standalone declaration has no invented enclosing subject. Multiple enclosing outlines can be supplied when that context requires them. This replaces a universal outline-stack parameter with an explicit context contract. The SDK representation of those context values remains open.

## Presenting declaration instances

The same instance also presents its contents to document readers. `render` takes a format and a page-occurrence ID, without a verification context. Its fragment, resource definitions, and initializer let the host compose several declarations on one page. [From declarations to checks and presentation](reading-and-checking.md#showing-declarations-in-a-book) explains the resource and initialization split.

## Language integrations

Language integrations group two workflows under each implementation language: running Bloom through its testing framework and writing flora through its SDK. Rust is the first example. The [testing adapter](../integrations/rust-testing.md) runs the CLI; the [flora SDK](../integrations/rust-sdk.md) implements component operations and wraps host calls. Neither determines which language the flora specifies: a Rust component can supply Mermaid kinds.

The Rust SDK derives agent response schemas with `schemars` and decodes JSON answers with Serde. Flora code inspects answers, requests revisions using an opaque context-scoped token, and decides criterion satisfaction itself. Finalization only releases conversation resources; host evidence handling is separate. This protocol avoids passing a flora-owned callback resource into a host-owned interface and does not require the WIT type system to express a conversation's lifetime relative to a borrowed context.

The SDK chapter walks through ordinary Rust traits for flora, kinds, declarations, and criteria, with snippets and anchors corresponding to the WIT operations. Generated bindings and resource tables remain SDK implementation details. Identity allocation and metadata storage are host-provided through the shared directory; Rust wrappers retain those handles. The proposed trait spellings, shared handles, parse helpers, export helper, asynchronous calling convention, test fixtures, and automatic cleanup wrapper remain open. The SDK chapter owns the interoperability guarantees; shared evidence policy and component semantics remain language-neutral. SDK implementation is deferred in the roadmap until that surface and a complete example are settled.

## Specifying flora with core declarations

The core flora supplies declarations for flora, contexts, and kinds, so Bloom can express its own vocabulary contracts. These declarations specify implementation exports and behavior. Exact implementation correspondence and required versus optional context-option notation remain open. Grammar belongs to the core flora. It has terminal/nonterminal buds and EBNF-esque expressions with `:declaration`, `:declarations`, and `:markdown`. The kind specification uses `declaration-kind`, with a `buds` list for child-kind definitions; there is no special module concept.

## Developing one list across a book

A flora specification introduces contexts and kinds in different explanatory passages. A trailing `…id…` names one declaration list; later `{bloom}` sections append to it with `:in destination`. This makes extension available to any declaration list without reopening or implicitly merging named declarations. Names are unique within a file; qualified destinations use workspace-relative paths by default and explicit `./` or `../` for file-relative paths. Identifier syntax is `[A-Za-z_][A-Za-z0-9_-]*`, permitting both snake_case and kebab-case while reserving colons for options and references.

Inline items precede contributions sorted by normalized workspace-relative source path and then position. Children are buds of the destination owner and inherit its context values. Their addresses follow that owner even when their source text moves to another file. Rendering connects the distributed passages to the list they develop. The representation of completed lists and source spans at the WIT boundary remains to be specified; contribution cycles and out-of-workspace path policy also need explicit treatment before implementation.

## Anchorbook and generic inspection

An Anchorbook flora supplies Markdown-bodied anchors, requirements, and decisions. Its grammar is `:markdown*`; the flora itself interprets record structure and exposes criteria. Markdown units are lines or indented blocks framed by matching `{`/`}` or `{{{`/`}}}`, with common indentation removed. Written test/proof obligations remain executable obligations. The anchor's `well-formed` criterion resolves authorities and checks their flora and kind.

Name resolution and search return host-owned declaration views, not another flora's instantiated resource. Views expose identity, provenance, kind, contents, parse tree when available, and criterion identities. Complete-index lookup supports forward references. The host discovers root declarations across the configured files, then follows their buds. This includes a named descendant even when its parent has no name. A lookup during construction reports unavailability while that collection is incomplete. Assessment-issued views share observation tracking; successful unique-name resolution depends on the absence of other matches. Hidden caches must not determine declaration meaning, and evidence remains host-managed.

## Following a declaration through the playground

A parse tree alone cannot tell an inspector which declarations a flora exposes. For example, a function can return two charts in reverse order. The inspector follows the returned handles and uses each handle’s original parse position to navigate back to source. Reconstructing the hierarchy from syntax would silently undo the guest’s choice.

Host-selected slots could identify an existing embedding but could not express an expansion such as `functions load, save`. The demo flora parses generated source through the loaded Rust kind when its buds are first requested. Rust constructs embedded Mermaid charts eagerly. In both cases the guest keeps the resulting host handles. Fresh component instances allow Rust → Mermaid → Rust without re-entering a suspended Wasm instance. Longer-lived stores and reuse across edits remain open.

## Resulting records

- Requirements — [R-grammar-vocabulary](../requirements.md#R-grammar-vocabulary), [R-anchorbook-vocabulary](../requirements.md#R-anchorbook-vocabulary), [R-markdown-specification](../requirements.md#R-markdown-specification), [R-rust-flora-sdk](../requirements.md#R-rust-flora-sdk), [R-flora-vocabulary](../requirements.md#R-flora-vocabulary), [R-cross-flora-contexts](../requirements.md#R-cross-flora-contexts), [R-blossoming](../requirements.md#R-blossoming), [R-verification-graph](../requirements.md#R-verification-graph), [R-declaration-presentation](../requirements.md#R-declaration-presentation).
- Decisions — [D-flora-parsing](../requirements.md#D-flora-parsing), [D-flora-grammar-format](../requirements.md#D-flora-grammar-format), [D-presentation-resources](../requirements.md#D-presentation-resources).
- Anchors — [A-example-construction](../inspection.md#A-example-construction), [A-example-parsing](../inspection.md#A-example-parsing), [A-grammar-composition](../grammar.md#A-grammar-composition), [A-markdown-grammar](../grammar.md#A-markdown-grammar), [A-anchorbook-records](../anchorbook-flora.md#A-anchorbook-records), [A-declaration-view](../component.md#A-declaration-view), [A-declaration-lookup](../references.md#A-declaration-lookup), [A-core-flora-specification](../core.md#A-core-flora-specification), [A-list-contributions](../flora.md#A-list-contributions), [A-rust-sdk-vocabulary](../integrations/rust-sdk.md#A-rust-sdk-vocabulary), [A-rust-sdk-construction](../integrations/rust-sdk.md#A-rust-sdk-construction), [A-rust-sdk-declaration](../integrations/rust-sdk.md#A-rust-sdk-declaration), [A-rust-sdk-inspection](../integrations/rust-sdk.md#A-rust-sdk-inspection), [A-rust-sdk-presentation](../integrations/rust-sdk.md#A-rust-sdk-presentation), [A-rust-flora-sdk](../integrations/rust-sdk.md#A-rust-flora-sdk), [A-declaration-kind](../flora.md#A-declaration-kind), [A-flora-kinds](../flora.md#A-flora-kinds), [A-itemlist-context](../flora.md#A-itemlist-context), [A-flora-grammar-dialect](../flora.md#A-flora-grammar-dialect), [A-flora-component](../component.md#A-flora-component), [A-blossoming](../flora.md#A-blossoming), [A-declaration-graph](../verification.md#A-declaration-graph), [A-mermaid-kinds](../mermaid.md#A-mermaid-kinds), [A-wit-declaration](../wasm.md#A-wit-declaration).

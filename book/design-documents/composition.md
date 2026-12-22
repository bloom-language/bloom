# Composing flora and specifying Bloom in Bloom

A Bloom declaration describes one thing. Its kind gives it a grammar, labeled links, and validation criteria. The flora packages that vocabulary as a WebAssembly component, typically authored in Rust. This split lets two declarations in the same program speak different specification languages and still become nodes in the same trust-but-verify graph.

A Rust function with a flowchart in its body motivated a way for one flora to admit syntax supplied by another. Naming all possible kinds in the Rust grammar would make the Rust flora depend on each extension. Instead, a flora declares a context, a kind references it, and an item list selects one context and admits kinds supporting it. Kinds may support multiple contexts; a shared context expresses a broader category without boolean context expressions. The always-available core flora declares `#code`, so a function body can use that context before it knows which optional flora the author will select. Quoted intent fits every item list, even if no available kind matches. The Mermaid flora contributes flowchart and sequence diagram kinds. The function example specifically needs its flowchart to support `#code`.

We use **context** because this describes both the place where declarations appear and the thing they constrain. A definition specifies eligibility and required context values; each enclosing declaration supplies the values for its own children. Parsing retains each child’s selected kind and tree. The parent asks the host to instantiate each child from its kind path and input tree, supplying the parent identity and context values. Passing a live child as an argument to a host registration method would make that import depend on a declaration resource exported by a flora. Instead the host calls the selected component and receives the resource as its return value. Each host wrapper can hold the child resource and the component bindings needed to call it. Discovering declarations by name uses project lookup; calling a known child follows the wrapper directly. This lets one parent return children implemented by several components in the same list. The typed Rust API for context values remains open.

We considered a dedicated grammar data structure at the component boundary. Grammar rules have recursive structure, while each item-list reference selects a single context. We also tried describing item lists in a table alongside the grammar, which meant a flora author had to keep each placeholder consistent with its table entry. The design instead carries a JSON grammar with a reserved symbol name such as `paragraphs[#core.code]` at the point of use. This leaves composition and lowering to Bloom. The [WIT draft](../component.md#wit-draft) gives contexts a record so metadata can grow, gives kinds resources so they can supply methods, and lends a host-owned `check-context` to each check. The WIT draft specifies the host operations.

Blossoming arose from wanting to express one kind through others. A source declaration can have verification criteria of its own. Discarding the source after expanding it would lose those checks. If A produces B and C, and B produces D, all four forms coexist and each is checked on its own terms. Expansion reaches a fixed point when another application adds no declarations.

The `wasm.wit` kind makes Bloom itself an interesting subject for specification. In the [self-description example](../wasm.md#bloom-describing-bloom), a named `wit flora-contract` declaration can require the `check-context` resource and leave details as intent. An annotation identifies the corresponding `.wit` file. Its exact spelling is illustrative. A possible Anchor Book flora goes one step further: an anchor could be a declaration whose authority references become graph edges. How its criteria would participate in verification is still open.

## Asking a declaration for its name

In `struct Character`, the kind is `rust.struct` and the declaration name is `Character`. In a function containing two anonymous `flowchart { … }` declarations, both diagrams have the same kind and enclosing implementation outline. Each diagram still has its own graph node. This is why the declaration resource exposes `name()` as optional and the kind supplies the answer from its syntax.

Bloom supplies the selected parse snapshot to `instantiate`, together with the parent, selected context values, and host Bloom context. Embedded children remain selected parses until their parent constructs its buds. Declaration resources expose contents, links, criteria, buds, and rendering; criterion resources perform `assess`. For a generated bud the producing flora synthesizes an input tree for the target kind. How that tree represents leaves without source spans remains open. The host tracks generic metadata and can issue declaration views without transferring another flora's resources.

### A Rust library for flora authors

Consider a Rust flora author implementing `struct`. They want to read the name field and iterate over field declarations, then retain the information their verifier needs. A Bloom library can fetch the JSON once, retain it inside the flora, and expose local accessors for the nodes, fields, and source text. This reuses the exact subtree that led Bloom to select `rust.struct`.

Another possibility is for the library to run Tree-sitter inside the flora. Bloom could offer a paragraph to candidate components and each could return a declaration handle for a complete match. The winning component could retain its native tree and borrow nodes from it during analysis or verification. If Bloom had already parsed the same input to select the kind, this approach would parse it twice. Moving candidate parsing into the flora raises two questions to revisit: how a grammar recognizes the extent of `paragraphs[#context]` while Bloom selects its nested items across flora, and how a qualified section returns a sequence of declarations. The draft currently uses the host-owned parse.

### Passing the selected parse to a flora

In options A through C, each kind supplies a grammar and Bloom parses the input to find a match. The choice is what the winning kind receives when Bloom calls `instantiate`.

| Option | Handoff | Consequence for the flora author |
| --- | --- | --- |
| A. Reparse the source | Bloom sends the original text. | The flora can use a native Tree-sitter node. It must be able to reproduce Bloom’s selected parse, including how the grammar treats paragraph lists. |
| B. Serialize the tree | Bloom sends a snapshot of the selected declaration in a Bloom-defined format, such as JSON. | An SDK can expose node, field, and source access over the snapshot. Bloom can store that same value in a parse cache and supply it directly on a cache hit. |
| C. Expose resource handles | Bloom sends a root node handle and serves requests for fields, children, and text. | The flora traverses the host’s tree on demand. The handles refer to a live host instance, so a persistent cache needs its own representation. |
| D. Use native Rust flora | Bloom and the flora call each other in Rust. | They can share native tree types. The build must arrange for the project’s selected flora crates to be available to the executable. |

The cache gives B a reason beyond performance. A saved declaration becomes a fixture that a flora author can feed directly to `instantiate`. For example, both a fresh and a cached `Character` should yield the same name and criteria. The same cached flowchart syntax could be instantiated inside two functions and receive different parent-supplied context values.

For a parse of a Bloom paragraph, byte zero is the start of that paragraph. Store its UTF-8 source once. Each node’s half-open span `[start, end)` indexes those bytes. The spans are parse results. Bloom tracks the paragraph’s current file offset separately from the parse cache key. Inserting prose above an unchanged paragraph in Markdown can therefore reuse the same parse. To display a diagnostic, add the paragraph’s current file offset to each endpoint of the node’s span.

The WIT draft uses B through `parsed-json`. The proposed snapshot stores source text once and describes each node by kind, named status, half-open byte span, and ordered children with optional field names. Schema versioning and cache invalidation across grammar changes remain open.

A future Bloom daemon could retain parse results across commands, possibly using Salsa for incremental computation. Both ideas remain open.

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

## Resulting records

- Requirements — [R-grammar-vocabulary](../requirements.md#R-grammar-vocabulary), [R-anchorbook-vocabulary](../requirements.md#R-anchorbook-vocabulary), [R-markdown-specification](../requirements.md#R-markdown-specification), [R-rust-flora-sdk](../requirements.md#R-rust-flora-sdk), [R-flora-vocabulary](../requirements.md#R-flora-vocabulary), [R-cross-flora-contexts](../requirements.md#R-cross-flora-contexts), [R-blossoming](../requirements.md#R-blossoming), [R-verification-graph](../requirements.md#R-verification-graph), [R-declaration-presentation](../requirements.md#R-declaration-presentation).
- Decisions — [D-flora-grammar-format](../requirements.md#D-flora-grammar-format), [D-presentation-resources](../requirements.md#D-presentation-resources).
- Anchors — [A-grammar-composition](../grammar.md#A-grammar-composition), [A-markdown-grammar](../grammar.md#A-markdown-grammar), [A-anchorbook-records](../anchorbook-flora.md#A-anchorbook-records), [A-declaration-view](../component.md#A-declaration-view), [A-declaration-lookup](../references.md#A-declaration-lookup), [A-core-flora-specification](../core.md#A-core-flora-specification), [A-list-contributions](../flora.md#A-list-contributions), [A-rust-sdk-vocabulary](../integrations/rust-sdk.md#A-rust-sdk-vocabulary), [A-rust-sdk-construction](../integrations/rust-sdk.md#A-rust-sdk-construction), [A-rust-sdk-declaration](../integrations/rust-sdk.md#A-rust-sdk-declaration), [A-rust-sdk-inspection](../integrations/rust-sdk.md#A-rust-sdk-inspection), [A-rust-sdk-presentation](../integrations/rust-sdk.md#A-rust-sdk-presentation), [A-rust-flora-sdk](../integrations/rust-sdk.md#A-rust-flora-sdk), [A-declaration-kind](../flora.md#A-declaration-kind), [A-flora-kinds](../flora.md#A-flora-kinds), [A-itemlist-context](../flora.md#A-itemlist-context), [A-flora-grammar-dialect](../flora.md#A-flora-grammar-dialect), [A-flora-component](../component.md#A-flora-component), [A-blossoming](../flora.md#A-blossoming), [A-declaration-graph](../verification.md#A-declaration-graph), [A-mermaid-kinds](../mermaid.md#A-mermaid-kinds), [A-wit-declaration](../wasm.md#A-wit-declaration).

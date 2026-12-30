# Flora component interface

Every flora implements the same WIT world. Bloom supplies a host-owned check context when it asks a declaration to check a criterion.

> **`A-flora-component`**: **Bloom checks kinds through a shared WebAssembly component interface**
> Property: The [WIT draft](#wit-draft) extends the snapshot interface with verification and presentation. Each kind receives a borrowed Bloom context and a source view. Bloom wraps a returned flora declaration and mediates calls between components. Declarations expose shallow diagnostics, syntax, properties, contents and logical buds. Criterion resources assess through a borrowed check context.
> Authority: `R-flora-vocabulary`; `R-verification-graph`; `R-declaration-presentation`; `R-declaration-links`
> - Criterion `discovery` [test]: Load two independently built flora through the same host bindings. From each, obtain its declared contexts and a kind resource and read the expected grammar from that resource.
> - Criterion `parsed-instance` [test]: Parse two adjacent named structs in a `rust.struct` section. Read each selected parse snapshot and check that its root covers only the corresponding struct. Instantiate each declaration and check that its name and contents describe only that struct, including on a later call after instantiation returns.
> - Criterion `check-context` [test]: Invoke `assess` on criteria of two declarations of the same kind with distinct host validation contexts. Check in the host that each invocation receives a borrow of the context associated with its declaration.
> - Criterion `incoming-links` [test]: Link two outline nodes to one declaration with different option lists and bodies. Invoke validation and then a criterion check; inspect the same source NodeIds, options, and bodies in both calls. Confirm that a sibling declaration receives neither link.
> - Criterion `validate-link` [test]: Invoke validation on two instances of one kind. Through the supplied host context inspect each link’s source node and return different decisions based on instance contents and link inputs. Report an error for rejection or a failed call, retaining the explanation and source location; acceptance does not mark a criterion satisfied.
> - Criterion `blossom-products` [test]: Generate source for a kind in another flora and request its parsing. Supply component `Foo`, distinct from the optional declaration name, and return the resulting host handle from `buds`. Return a second child from a different flora in the same list and read the expected contents through each handle. Resolve that address and call the retained declaration in its owning component without an outline selector.
> - Criterion `enclosing-outlines` [test]: Instantiate identical diagrams under sibling functions with distinct implementation outline IDs supplied through context values. Trace both requests through the host to the selected flowchart kind. Inspect each child through its returned handle and observe its own enclosing subject; a standalone child receives no invented enclosing subject. Preserve multiple enclosing subjects when the context contract requires them.

## Outlining source files

Bloom asks a flora to outline a source. The flora decides what counts as an item and how to recognize it. Two flora can share the Rust library `bloom-outline` while remaining independently built WebAssembly components.

```mermaid
flowchart TB
    accTitle: How Bloom obtains outlines from flora
    accDescr: The host calls Rust and Markdown providers through WIT. Each component can compile the same outline library into its own Wasm binary. Markdown can request a Rust outline through the host.
    H["Bloom host<br/>Workspace discovery · Outline lookup<br/>Source mapping · Evidence tracking"]
    R["Rust flora · Wasm<br/>Declaration kinds · Outline providers"]
    M["Markdown flora · Wasm<br/>Declaration kinds · Outline providers"]
    L["bloom-outline · Optional Rust library<br/>Tree-sitter · Language profiles<br/>Fingerprints · Attachments · Structural search"]
    H -->|WIT| R
    H -->|WIT| M
    M -->|Request a Rust outline via WIT| H
    R -.->|Compiles in| L
    M -.->|Compiles in| L
```

The solid arrows show calls at runtime. The dotted arrows show build dependencies. A flora can use a different parser and still participate through the same WIT interface.

### Markdown sections and examples

The Markdown flora supplies `markdown.file` for `.md` files. A `document` contains top-level headings and fenced code blocks. Each `heading` owns its section through the start of the next heading of equal or higher rank, or the end of the document. Subheadings and fences belong to the innermost open section. For example, `guide.md#heading[Setup]/heading[Build]/code[rust]` selects a Rust fence under **Build**. The selector uses the heading’s inline text. The name span preserves its original spelling, including Markdown formatting.

A `code` item uses the first word of the fence info string as its name. An unlabeled fence is anonymous. A Rust fence can contain a wrapped `rust.file` outline when the provider is available and the body maps to a contiguous slice. The fence remains selectable on its own. Headings inside examples, block quotes and lists do not open document sections.

### Content and workspace occurrences

`bloom-context.outline-source` returns `outline-content`. It describes local source, structure and fingerprints. A provider can inspect or embed the result without knowing where it will appear. Enumerating content children can fail when a provider fails or supplies invalid spans.

An `outline` is one occurrence of that content in a completed workspace snapshot. Its `id()` combines the file path with a selector. Its `content()` gives the placement-independent view. Its `children()` are attached occurrences in source order and its `parent()` is absent only at a file root. Across an embedding boundary the Rust root can therefore have a Markdown fence as its parent.

`bloom-context.resolve-outline` looks up an address in that snapshot. Lookup is unavailable while providers assemble outlines. Every returned occurrence has an address that resolves back to it in the same snapshot. Moving content can change its address without changing its local structure.

### Mapping a span back to a file

In the example workspace, the Rust fence in `spec/guide.md` opens on line 5. The Markdown provider passes the code between the fences to `rust.file`. For Rust, `pub fn example()` begins at byte zero. The statement on the second line of that input appears on line 7 of the file. **Source mapping** is how Bloom translates the local byte range of that statement into the range Meta highlights in the original document.

Bloom retains the origin of each `source.slice` privately. Adding a paragraph above the fence moves the highlight in the file while leaving the Rust input and its local ranges unchanged. A Rust comment section has one retained slice per line. Each slice starts after the indentation, comment marker and at most one space. It keeps the original line ending. Bloom concatenates the slices for parsing and uses their file offsets to project each diagnostic and syntax highlight back to the original text. A diagnostic at a join points to the start of the next retained slice. Generated text can have no corresponding file range.

### Discovering declarations within an outline

Each provider chooses which regions of an item's source it offers for Bloom discovery. A Rust provider can group adjacent doc comments and strip their prefixes. A Markdown provider can skip directives inside example fences. The provider reports the regions and their owning item. Bloom parses the declarations within them using the loaded vocabulary. An item can have attachments without contributing any declarations.

Both `flora-outline-content` and its host wrapper `outline-content` expose `declaration-regions()`. Each region belongs directly to the item reporting it. Its body is an ordered list of non-overlapping slices. The slices and optional selector use half-open UTF-8 byte ranges relative to that item. The provider chooses paragraph mode, points at a selector, or reports an invalid directive with a message and the offending range. Bloom validates the spans, orders contributions by file position and rejects overlapping bodies. It resolves selectors against the loaded vocabulary. The inspection snapshot records the owning outline item on every resulting root. Only regions from the file provider contribute workspace declarations. A Rust outline embedded in a Markdown example remains browsable without making the example’s comments part of the program.

> **`A-outline-providers`**: **Flora compose source outlines through Bloom**
> Property: A named provider receives a source and returns a `flora-outline-content`. Bloom wraps each local item on demand and retains already wrapped subtrees. An `outline-content` exposes local structure without a workspace address. Each attached `outline` has a resolvable `outline-id`, its content, ordered children and an optional parent. Properties address occurrences by path and selector.
> Authority: `D-host-mediated-resources`; `R-workspace-inspection`; `R-inspection-parity`
> - Criterion `markdown-sections` [test]: Load the Markdown flora alone. Select nested headings and their fenced examples. Check section boundaries, formatted heading names and name ranges. Keep Rust fences selectable without Rust and ignore heading syntax inside examples. Loading only the demo flora leaves Markdown files undiscovered.
> - Criterion `composition` [test]: Return a local Markdown heading and delegate a fenced source slice to Rust. Follow the wrapped function to its original bytes and line in the Markdown file.
> - Criterion `occurrences` [test]: Resolve a file root and a nested occurrence through the component interface. Check that the root has an empty selector and no parent. Navigate children in source order across provider boundaries, follow parents back to the root, and resolve the returned IDs again. Check content and local ranges independently of placement. Reject missing and ambiguous addresses.
> - Criterion `selectors` [test]: Resolve a nested method from a declaration in an earlier file. Report ambiguous siblings until an ordinal selects one. Compare the selected source in Meta with the inspection snapshot.
> - Criterion `hashes` [test]: Edit a named function body. Check that the content hash changes and the identity hash stays the same. Select an unnamed item by its displayed identity hash.
> - Criterion `fingerprints` [test]: Edit the body of a method. Check that the enclosing implementation's structural fingerprint changes, its own fingerprint remains stable and a sibling method retains both fingerprints. Reformat whitespace ignored by the language and check that only the exact byte hash changes.
> - Criterion `recovery` [test]: Introduce a syntax error beside an intact method. Keep the method selectable and map the provider's local diagnostic to the original file.
> - Criterion `regions` [test]: Put the same Bloom directive in a Rust doc comment, a Rust string, Markdown prose and a Markdown example fence. Discover only the comment and prose declarations. Check their enclosing items and original source ranges.
> - Criterion `boundaries` [test]: Exclude a source from discovery and reference it from a property. Keep the declaration visible and report the unresolved target without loading the excluded file.

A provider advertises the file extensions it handles. To delegate a slice, call `bloom-context.outline-source` with a qualified provider and the slice. Each `flora-outline-content-child` is either `local(flora-outline-content)` or `wrapped(outline-content)`. Bloom retains the owning component until it has cached the children of each wrapper. The provider needs no identity allocator.

Bloom hashes each item's exact source bytes. The provider supplies a versioned fingerprint scheme, a structural fingerprint covering the item and its descendants, and an own fingerprint excluding descendants. This lets a check depend on the enclosing implementation separately from any one method. A change of scheme invalidates comparisons under the old rules. Bloom derives an anonymous item's address from its provider, kind, scheme and own fingerprint. Providers that omit structural fingerprints use exact source bytes for anonymous identity. Siblings with the same kind and label use one-based ordinals in source order.

### Rust source items

`rust.file` uses the Tree-sitter Rust grammar in the component. A trait implementation has a two-part name with the self type first and the trait second. An item owns its outer doc comments, attributes and [attached ordinary comments](parsing.md#writing-declarations-in-rust-comments). The enclosing outline retains standalone comments as `standalone-comment` attachments. Inner doc comments belong to their container. The provider reports a name span, ordered attachments and shallow syntax diagnostics relative to each item's input. Bloom checks these ranges before mapping them to the enclosing file.

The `bloom.rust.structural.v1` scheme hashes the syntax tree with token boundaries and the contents of literals intact. It includes attributes and documentation words, ignores ordinary comments and skips formatting between tokens. The full digest includes the structural fingerprints of child items in order. The own digest omits those children. A provider with different rules identifies its scheme separately.

## Constructing declarations

> **`A-host-mediated-children`**: **Bloom wraps local children on demand and retains existing handles**
> Property: Buds, embedded syntax and nested properties accept `flora-declaration-child` values. Bloom wraps a local implementation in its exporting instance without parsing it. A wrapped value keeps its original owner. Bloom obtains each collection once per wrapper and preserves order. A reference adds no containment.
> Authority: `D-host-mediated-resources`
> - Criterion `mixed-buds` [test]: Return a directly constructed item and a wrapped group together. Enumerate twice, check both wrappers are reused in order, and read the group's buds through the host handle.
> - Criterion `local-occurrences` [test]: Give an embedded item, a property and a bud the same name and text. Check that the local occurrences remain distinct and that the embedded token maps to its original source.
> - Criterion `shared-wrapped` [test]: Reach the same wrapped grandchild twice through properties and once through its group's buds. Check for one record whose logical parent remains the group.

The [general pattern](requirements.md#D-host-mediated-resources) uses `x`, `flora-x` and `flora-x-child`. For declarations the component exports the following variant.

```wit
variant flora-declaration-child {
    local(flora-declaration),
    wrapped(declaration),
}
```

Outline providers use the same pattern for [source items](#A-outline-providers).

For a local child, Bloom obtains the kind and input from the implementation. A direct parse already supplies both. The host calls `buds` on demand and retains the result, including a failure. Readers of the host resource receive ordinary `declaration` handles.

A declaration returns named `property-value` variants. Use `json` for plain data and `declaration-ref` for a local or wrapped child. Guest-owned `property-list` and `property-object` resources nest these values. Field names are unique within an object. Use `outline-ref` for an item addressed by a file path and selector. Bloom reserves `$declaration` and `$outline` for references in the [inspection snapshot](inspection.md#inspect-the-constructed-declarations). Multiple references to the same wrapped declaration lead to one record.

### Worked example: a Rust function with a Mermaid flowchart

In the [`load_configuration` declaration](program.md#flowcharts), the author writes one Rust function with an anonymous flowchart inside it. The chart asks whether a configuration file exists in the user's home directory, then whether one exists in `/etc`. Its paths describe the behavior of the enclosing function. Follow that declaration from its selected parse to a call on the live flowchart:

```mermaid
sequenceDiagram
    accTitle: Constructing and visiting the flowchart in load_configuration
    participant Rust as Rust flora
    participant Host as Bloom host
    participant Mermaid as Mermaid flora

    Host->>Rust: parse-declaration(context, source)
    Rust->>Host: parse-declarations(core.code, body slice)
    Host->>Mermaid: parse-declaration(context, paragraph)
    Mermaid-->>Host: Chart instance (flora-declaration)
    Note over Host: Wrap the Mermaid component and chart instance
    Host-->>Rust: Chart handle (declaration)
    Rust-->>Host: Function instance retaining the chart handle

    Note over Rust,Mermaid: Later, during traversal
    Host->>Rust: function.buds(context)
    Rust-->>Host: List containing wrapped(chart handle)
    Host->>Mermaid: Forward child.contents() to the flowchart
    Mermaid-->>Host: Flowchart contents
```

1. **Select the child.** Rust slices the function body and asks Bloom to parse it in `#core.code`. Bloom offers the diagram paragraph to eligible kinds.
2. **Keep the handle.** Bloom calls the selected Mermaid kind's `parse-declaration`. On success, Mermaid returns its own `flora-declaration` for this chart. Bloom retains the resource with its component instance and gives Rust a host-defined `declaration` handle for the pair. The Rust function stores that handle. A kind can decline the paragraph. Bloom supplies an error handle when no kind accepts it.
3. **Visit the same chart.** Later, the host traverses the function and calls `buds(context)`. The function returns a list containing `wrapped` with a clone of its stored handle. Calling `contents()` on that handle reaches the original chart in the Mermaid component, which supplies its serialized contents. The chart can be anonymous because the wrapper already identifies both the component and the instance.

#### Where a declaration handle dispatches

Both host handles have the WIT type `declaration`. Each wraps exactly one `flora-declaration` in the component that created it. Calling `contents()` on the function handle reaches the Rust instance. Calling the same method on the handle returned for its bud reaches the Mermaid instance.

```mermaid
flowchart LR
    accTitle: Dispatch targets for the function and its flowchart
    subgraph host["Bloom host"]
        fnHandle["declaration<br/>function handle"]
        chartHandle["declaration<br/>chart handle"]
    end
    subgraph rust["Rust flora"]
        fnInstance["flora-declaration<br/>load_configuration"]
    end
    subgraph mermaidFlora["Mermaid flora"]
        chartInstance["flora-declaration<br/>anonymous flowchart"]
    end
    fnHandle -->|dispatches to| fnInstance
    chartHandle -->|dispatches to| chartInstance
```

The kind path selects a constructor in the vocabulary used for the parse. A declaration address such as `spec/game.md:run` identifies an instance. Forwarding through a retained handle requires no project-wide map from identities to live resources.

A source exposes `text()`, `slice(range)` and `clone()`. Slices use half-open UTF-8 byte ranges relative to the current view. Bloom validates boundaries and keeps absolute locations private. Slicing the function body gives its first byte offset zero, even when the function moves.

Bloom wraps each returned declaration, including anonymous ones. Cloning the handle refers to the same declaration. A provisional declaration and its children may be dropped without a callback. Parsing must have no externally visible side effects. The parser receives no identifier. Bloom derives containment from the returned syntax and buds. Numeric labels in Meta are local to the snapshot.

The flora chooses which subparses belong in `syntax()`. Token highlights carry capture names and local spans. Embedded handles must originate within the enclosing source, in source order without overlap. Each declaration reports only its own diagnostics. Bloom projects nested diagnostics and highlights through these edges. A flora decides its own recovery status independently of its children.

Use `generated-source` and `parse-declaration` for an exact target, even within the same flora. Generated text has its own origin. The SDK memoizes lazy buds, including failures. A chart may participate in both syntax and buds, a quoted intent only in syntax, and a generated function only in buds.

## Bloom context and declaration views

A host-owned `bloom-context` resolves declaration paths and finds all declarations with a given name. It returns opaque host-owned `declaration-view` resources. These expose identity, optional name, flora and kind path, optional source and inspection properties, serialized contents, and criterion identities. They never expose the defining flora's declaration resource. A generated declaration can lack source provenance and an inspectable source parse even though its constructor received a synthesized tree. A flora may privately cache its own objects; no cross-flora downcast protocol is required.

Instantiation and bud construction can request child instantiation through this context. Link contribution and assessment use its lookup operations. `check-context.bloom()` provides the same lookup operations within an assessment's observation scope. Criterion results are obtained through `check-context.read` using the criterion identity: the host assesses on demand and returns the complete evidence record only for a satisfied criterion. Unsatisfied prerequisites and dependency cycles are errors.

The host discovers declarations in all [configured project sources](configuration-and-build.md#A-project-sources), assembles list contributions with their destination owners, and instantiates the authored top-level declarations. Their host `declaration` handles form the project's root set. For example, a function containing a flowchart contributes one root. The flowchart is reached through the function's buds. A declaration contributed from another file is likewise reached through its destination owner.

Starting from those roots, the host asks each wrapped instance for its optional name and its buds and follows the child handles recursively. Anonymous declarations participate in traversal and can have named descendants. Project-wide name search returns each matching declaration identity once. An implementation can index the results of traversal. Until discovery and traversal are complete, a lookup requiring the complete project reports `index-unavailable`. Semantic checks such as authority resolution can then see forward references across files.

A declaration view is scoped to the context that issued it. Its inspected metadata and contents, and lookup result collections including empty and ambiguous results, are recorded during assessment. Adding another same-named declaration invalidates a prior unique-name resolution. The host rejects use after the issuing scope ends, even though WIT cannot express that lifetime statically. Other evidence invalidation policy remains open.

> **`A-declaration-view`**: **Cross-flora inspection exposes tracked host views without foreign resources**
> Property: Bloom contexts return host-owned views exposing generic declaration data and criterion identities without transferring another flora's declaration resource. Assessment-issued views and searches share their check context's observation scope and expire with it. Required criterion results use the check context's satisfied-result semantics.
> Authority: `R-flora-vocabulary`; `R-declaration-links`; `R-verification-graph`
> - Criterion `generic-data` [test]: Inspect declarations from two flora and a generated bud. Preserve identity, flora/kind, contents, criteria, and available provenance; report absent source/tree honestly without returning foreign declaration handles.
> - Criterion `search-observations` [test]: Record empty, unique, and ambiguous searches. Add a second same-named declaration after a successful unique resolution; invalidate that result even though the original declaration's contents did not change.
> - Criterion `scope` [test]: Inspect a view during assessment and verify its observations belong to that assessment. Retain the handle after the scope ends and reject further data access.
> - Criterion `criterion-result` [test]: Obtain criterion identities through a view and read their complete evidence through the check context. Assess an uncached prerequisite; propagate unsatisfaction and dependency-cycle errors rather than usable successful output.

## Links and bud addresses

`validate-incoming-link` receives a `link` and borrowed check context during loading. For an incoming link, `node-id` is its source; the receiver is its target. Options and body retain their authored values. Validation admits an association but does not establish criterion satisfaction. Anchor authority well-formedness is a criterion, not a mandatory generic loading check.

`incoming-links` and `outgoing-links` contribute edges; check-context queries inspect the assembled graph. `node-id` is a variant of outline address or fresh identity. The verification draft still proposes a directory for graph metadata. The parsing interface needs no directory. Unresolved anchor authorities produce no fabricated edge and are reported by `well-formed`.

`buds` exposes authored children and generated declarations with optional child components. The host checks component validity and uniqueness beneath the parent. Named-list contributions belong to their destination owner. The [blossoming contract](flora.md#A-blossoming) retains original and intermediate forms together.

## Presentation calls

`render` receives a requested format and occurrence identifier and returns a fragment, page resources, and optional initialization. It does not assess criteria. The `rendering` interface defines the exchanged values; [Presenting declarations](presentation.md) defines host assembly.

## WIT draft

The proposed verification world includes identity, directory, inspection, graph, rendering, and verification. Flora export declarations and kinds/contexts. Imported host interfaces exchange their own resources and transferable data, avoiding dependencies on another component's exported declaration type.

```wit
{{#include ../design/flora.wit}}
```

# Flora component interface

Every flora implements the same WIT world. Bloom supplies the trust-but-verify context when it asks a declaration to check a criterion.

> **`A-flora-component`**: **Bloom checks kinds through a shared WebAssembly component interface**
> Property: Each flora implements the `flora` world in the [WIT draft](#wit-draft). Discovery returns contexts and kind handles. `kind.instantiate` borrows a selected parse tree and receives a parent, context values, and a borrowed Bloom context. Declaration resources expose contents, incoming/outgoing link contributions, criteria, buds, rendering, and incoming-link validation. Criterion resources assess through a borrowed check context. For every declaration the host selects the kind by its vocabulary path, calls its constructor with the input tree, and wraps the returned resource in a host declaration handle. The parent supplies any child address component at construction. Its buds are host-provided declaration handles. Parent-supplied context values identify the subjects constrained by children.
> Authority: `R-flora-vocabulary`; `R-verification-graph`; `R-declaration-presentation`; `R-declaration-links`
> - Criterion `discovery` [test]: Load two independently built flora through the same host bindings. From each, obtain its declared contexts and a kind resource and read the expected grammar from that resource.
> - Criterion `parsed-instance` [test]: Parse two adjacent named structs in a `rust.struct` section. Read each selected parse snapshot and check that its root covers only the corresponding struct. Instantiate each declaration and check that its name and contents describe only that struct, including on a later call after instantiation returns.
> - Criterion `check-context` [test]: Invoke `assess` on criteria of two declarations of the same kind with distinct host validation contexts. Check in the host that each invocation receives a borrow of the context associated with its declaration.
> - Criterion `incoming-links` [test]: Link two outline nodes to one declaration with different option lists and bodies. Invoke validation and then a criterion check; inspect the same source NodeIds, options, and bodies in both calls. Confirm that a sibling declaration receives neither link.
> - Criterion `validate-link` [test]: Invoke validation on two instances of one kind. Through the supplied host context inspect each link’s source node and return different decisions based on instance contents and link inputs. Report an error for rejection or a failed call, retaining the explanation and source location; acceptance does not mark a criterion satisfied.
> - Criterion `blossom-products` [test]: Generate an input tree for a kind in another flora and request its instantiation. Supply component `Foo`, distinct from the optional declaration name, and return the resulting host handle from `buds`. Return a second child from a different flora in the same list and read the expected contents through each handle. Resolve that address and call the retained declaration in its owning component without an outline selector.
> - Criterion `enclosing-outlines` [test]: Instantiate identical diagrams under sibling functions with distinct implementation outline IDs supplied through context values. Trace both requests through the host to the selected flowchart kind. Inspect each child through its returned handle and observe its own enclosing subject; a standalone child receives no invented enclosing subject. Preserve multiple enclosing subjects when the context contract requires them.

## Constructing declarations

### Worked example: a Rust function with a Mermaid flowchart

In the [`load_configuration` declaration](program.md#flowcharts), the author writes one Rust function with an anonymous flowchart inside it. The chart asks whether a configuration file exists in the user's home directory, then whether one exists in `/etc`. Its paths describe the behavior of the enclosing function. Follow that declaration from its selected parse to a call on the live flowchart:

```mermaid
sequenceDiagram
    accTitle: Constructing and visiting the flowchart in load_configuration
    participant Rust as Rust flora
    participant Host as Bloom host
    participant Mermaid as Mermaid flora

    Host->>Rust: Instantiate load_configuration from its parse
    Rust->>Host: instantiate-child(flowchart kind, chart subtree,<br/>function identity, address, context, options)
    Host->>Mermaid: flowchart kind.instantiate(...)
    Mermaid-->>Host: Chart instance (flora-declaration)
    Note over Host: Wrap the Mermaid component and chart instance
    Host-->>Rust: Chart handle (declaration)
    Rust-->>Host: Function instance retaining the chart handle

    Note over Rust,Mermaid: Later, during traversal
    Host->>Rust: function.buds(context)
    Rust-->>Host: List containing a clone of the child handle
    Host->>Mermaid: Forward child.contents() to the flowchart
    Mermaid-->>Host: Flowchart contents
```

1. **Select the child.** The function's parse identifies the Mermaid flora, its `flowchart` kind, and the subtree containing the home-directory and `/etc` decisions. The Rust constructor passes that selection to `bloom-context.instantiate-child`, supplying the function's identity as parent and the context values identifying the function the chart constrains.
2. **Keep the handle.** Bloom calls the selected Mermaid kind's `instantiate`. On success, Mermaid returns its own `flora-declaration` for this chart. Bloom retains the resource with its component instance and gives Rust a host-defined `declaration` handle for the pair. The Rust function stores that handle. A failed constructor returns no child handle.
3. **Visit the same chart.** Later, the host traverses the function and calls `buds(context)`. The function returns a list with a clone of its stored handle. Calling `contents()` on that handle reaches the original chart in the Mermaid component, which supplies its serialized contents. The chart can be anonymous because the wrapper already identifies both the component and the instance.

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

Each kind receives a borrowed `bloom-context` when asked for its grammar. It calls `create-grammar-from-json` with the grammar description. The host can register every grammar before resolving context references. A flora obtains a registered grammar through `grammar-for` and passes it with generated source to `bloom-context.parse`. The grammar describes the syntax and the context supplies the eligible vocabulary. Parsing does not instantiate a declaration.

A constructor borrows a host-owned `parse-tree`. Its `json()` method returns one parse for local traversal. Every byte range in that value is relative to that tree’s input. The tree’s `span()` places its input in a `parse-origin`, either a parent tree or an absolute location such as the editor buffer or a generated source. Follow these resources to translate a diagnostic. Generated sources have their own locations even if their text also occurs in the editor.

Only a selected embedded declaration yields a further tree. Use `subtree-from-path` with zero-based child indices counting punctuation, or `subtree-from-json` with the embedding node including its parent-relative range. Both return the host’s existing selection and its own grammar. An identifier, modified node or ambiguous match is an error. A flora cannot supply arbitrary JSON as a constructor input.

A flora can instantiate children eagerly, defer them until `buds(context)`, or combine the two. It retains handles so repeated calls return the same logical identities. The SDK memoizes lazy enumeration, including failures. A `fresh-id` supports ordering, hashing and cloning. Numeric labels in Meta are local to inspection.

A blossom uses `instantiate-child` with its target kind path and a synthesized input tree. The tree describes the constructor input even when there is no authored text or source span. The parent supplies the optional address component when it asks the host to instantiate the child. It retains the host handles and returns a list of them from `buds`, even when the children belong to several flora. Re-enumerating retained children preserves their identities.

## Bloom context and declaration views

A host-owned `bloom-context` resolves declaration paths and finds all declarations with a given name. It returns opaque host-owned `declaration-view` resources. These expose identity, optional name, flora and kind path, optional source and parse tree, serialized contents, and criterion identities. They never expose the defining flora's declaration resource. A generated declaration can lack source provenance and an inspectable source parse even though its constructor received a synthesized tree. A flora may privately cache its own objects; no cross-flora downcast protocol is required.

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

`incoming-links` and `outgoing-links` contribute edges; check-context queries inspect the assembled graph. `node-id` is a variant of outline address or fresh identity. The host directory allocates identities and stores parent/name metadata; it does not store or return flora resources. Unresolved anchor authorities produce no fabricated edge and are reported by `well-formed`.

`buds` exposes authored children and generated declarations with optional child components. The host checks component validity and uniqueness beneath the parent. Named-list contributions belong to their destination owner. The [blossoming contract](flora.md#A-blossoming) retains original and intermediate forms together.

## Presentation calls

`render` receives a requested format and occurrence identifier and returns a fragment, page resources, and optional initialization. It does not assess criteria. The `rendering` interface defines the exchanged values; [Presenting declarations](presentation.md) defines host assembly.

## WIT draft

The host imports include identity, directory, inspection, graph, rendering, and verification. Flora export declarations and kinds/contexts. Imported host interfaces exchange their own resources and transferable data, avoiding dependencies on another component's exported declaration type.

```wit
{{#include ../design/flora.wit}}
```

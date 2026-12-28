# Writing flora with the Rust SDK

A Rust flora is a collection of ordinary Rust types implementing SDK traits. The author defines vocabulary, constructs declarations, and writes criteria and presentations. The SDK handles generated bindings, exported resources, and calls to host services. Authors do not implement generated WebAssembly resource interfaces or maintain resource tables themselves.

This chapter proposes the Rust surface corresponding to the [WIT operations](../component.md#wit-draft). The trait and helper spellings below are a design draft; snippets show selected methods rather than a complete crate. The intended behavior is specified by the anchors beside them. SDK implementation status belongs in the [roadmap](../roadmap.md#further-work).

The running example is a documentation flora. Its `setting` kind describes a configuration setting. A declaration accepts links from documentation, exposes a criterion requiring exactly one linked document that explains the setting, and renders the setting for readers. It illustrates both deterministic and agentic assessment without requiring the flora itself to specify Rust code.

## Creating a flora and exposing its vocabulary

The host supplies a `Directory` when creating a flora. A factory retains that service and constructs the kinds it exposes. An SDK export helper connects the factory to Bloom; the user-facing factory returns an ordinary Rust value.

```rust,ignore
fn create(directory: Directory) -> DocumentationFlora {
    DocumentationFlora { directory }
}

impl Flora for DocumentationFlora {
    fn name(&self) -> FloraName {
        FloraName::new("documentation")
    }

    fn contexts(&self) -> Vec<Context> {
        vec![Context {
            name: ContextName::new("setting"),
            required_options: vec![],
        }]
    }

    fn kinds(&self) -> Vec<Arc<dyn Kind>> {
        vec![Arc::new(SettingKind::new(self.directory.clone()))]
    }
}
```

This maps the factory to WIT `create`, and the three trait methods to `flora.name`, `flora.contexts`, and `flora.kinds`. The proposed `Arc` handles keep Rust objects alive across calls; the exact shared-handle type remains open. Cloning the `Directory` wrapper shares access to the supplied host service rather than creating a separate identity namespace.

The crate remains part of the author's Cargo workspace and is selected through [`Bloom.toml`](../configuration-and-build.md). The SDK's packaging/export helper and the exact Cargo setup need a worked example once their spellings are settled.

> **`A-rust-sdk-vocabulary`**: **Rust vocabulary implementations are callable through the flora interface**
> Property: Rust authors implement SDK traits and a factory receiving the host directory. The SDK exports the corresponding flora and kind operations, preserves their values, and keeps returned Rust objects available for later calls without requiring handwritten binding or resource-table code.
> Authority: `R-rust-flora-sdk`; `R-flora-vocabulary`
> - Criterion `discovery` [test]: Build the documentation flora from SDK trait implementations and its export helper. Load it through the host and compare its name, contexts, kind names, grammars, and blossom capability with the Rust implementations.
> - Criterion `declaration-list` [test]: Build a grammar using `declarations_list` with one context and inspect its lowered reference. Parse a list with matching kinds from two flora, including a kind with additional contexts; reject a kind without the selected context. Do not expose boolean context predicates in the builder.
> - Criterion `retained-kind` [test]: Retain a discovered kind after the discovery call returns and invoke its grammar and instantiation methods. Observe the same kind state and host directory namespace.

## Defining a kind and constructing declarations

A kind supplies its grammar and tells Bloom which contexts it supports. Bloom parses an authored declaration before invoking `instantiate`; the SDK gives the Rust method the same parent, optional context, options, and selected parse.

```rust,ignore
trait Kind {
    fn name(&self) -> &str;
    fn contexts(&self) -> Vec<ContextId>;
    fn grammar(&self) -> Grammar;
    fn can_blossom(&self) -> bool;
    fn instantiate(
        &self,
        bloom: &BloomContext,
        parent: NodeId,
        context: Option<ContextId>,
        options: &[LinkOption],
        input: &ParsedJson,
    ) -> Result<Arc<dyn Declaration>, Error>;
}
```

`Grammar` wraps a host resource created with `bloom-context.create-grammar-from-json`. A build script can call `bloom_sdk_build::grammar("grammar.js", "grammar.json")` to evaluate trusted JavaScript with upstream Tree-sitter and write the result into Cargo’s output directory. Embed that JSON in the component. JavaScript execution stays at build time. The SDK offers Tree-sitter-style grammar constructors with a Bloom composition point selecting a single context:

```rust,ignore
field("body", declarations_list(context("core", "code")))
```

A singular `declaration` builder accepts the same context selector as `declarations_list`. Every kind is also an implicit context accepting that kind. The grammar flora spells these operations `:declaration` and `:declarations`.

The enclosing grammar supplies punctuation such as braces. The SDK lowers this constructor to `paragraphs[#core.code]`; authors do not write that transport spelling themselves. A kind can advertise multiple contexts, but each declaration list selects exactly one. Broader categories use shared contexts, not `any` or `all` expressions.

Bloom determines paragraph extents with its independent cover grammar before dispatching to kind grammars; explicit sections use their fenced extent. Kind lexical controls do not redefine those boundaries. Bloom requires exactly one applicable kind for each declaration, independently of precedence inside a kind's grammar.

The selected parse includes the kind and parse tree for each embedded declaration, without instantiating it. The enclosing declaration calls the host through `BloomContext` with the selected kind path, subtree, parent identity, context, and values. It retains the returned host declaration handle for its buds. For example, it supplies the enclosing function identity to a child admitted in a function-body context. The SDK preserves the flora-qualified `ContextId`, including when the child kind comes from another flora.

`ParsedJson` still wraps the WIT parse snapshot in this draft. Typed parse traversal and the snapshot schema remain open; the SDK must preserve the selected input when it offers a more convenient representation.

### Identity is a host service

The setting implementation asks the directory for an identity before constructing the declaration:

```rust,ignore
let id = self.directory.fresh(Entry::Declaration(DeclarationEntry {
    parent,
    name: Some(name.clone()),
}));
let declaration = Setting { id, name, description };
```

`Directory::fresh` calls the host. It always allocates a distinct identity, even when metadata matches an existing entry. `lookup` retrieves metadata, not a declaration object. A declaration stores the returned handle and returns a clone from `identity()`; cloning preserves logical identity. The SDK exposes identity equality, ordering, and hashing for Rust maps and sets using the host's identity semantics, without implying stability across runs.

The parent may be an outline node or a declaration's fresh identity. A criterion obtains its own identity using a criterion entry containing its owner's identity and its criterion name. Neither an optional display name nor a reference path substitutes for identity.

> **`A-rust-sdk-construction`**: **Rust construction preserves parsed inputs and host identities**
> Property: The SDK forwards instantiation inputs without losing parent, context, options, or parse data. Identity allocation and metadata lookup use the host directory shared across flora. Cloned identity handles preserve equality, ordering, and hashing; distinct allocations remain distinct regardless of names or metadata.
> Authority: `R-rust-flora-sdk`
> - Criterion `instantiate-inputs` [test]: Instantiate two declarations with distinguishable parents, contexts, options, and selected parses. Inspect the inputs in Rust and the resulting declaration contents through the host; no data crosses between instances. Include an embedded child whose context is defined by a different flora and check that its parent supplies the expected context values when constructing buds.
> - Criterion `directory` [test]: Allocate equal metadata twice and observe distinct identities. Clone one handle and use both handles as equal keys in Rust hash and ordered maps. Retrieve matching metadata through the host directory from another flora.
> - Criterion `parent-and-owner` [test]: Construct declarations with outline and fresh parents and a criterion owned by one declaration. Check the directory entries retain those exact relationships.

## Implementing declarations and building the graph

The `Declaration` trait exposes the instance operations:

```rust,ignore
trait Declaration {
    fn identity(&self) -> FreshId;
    fn name(&self) -> Option<DeclarationName>;
    fn contents(&self) -> Result<String, Error>;
    fn outgoing_links(&self, bloom: &BloomContext) -> Result<Vec<Link>, Error>;
    fn incoming_links(&self, bloom: &BloomContext) -> Result<Vec<Link>, Error>;
    fn criteria(&self) -> Vec<Arc<dyn Criterion>>;
    fn buds(&self, bloom: &BloomContext) -> Result<Vec<HostDeclaration>, Error>;
    fn validate_incoming_link(
        &self, link: &Link, context: &CheckContext,
    ) -> Result<(), Error>;
    fn render(&self, request: &RenderRequest) -> Result<Rendered, RenderError>;
}
```

The two link methods contribute edges; they do not return all edges in the assembled graph. `CheckContext` queries that assembled graph, including contributions from other flora and source comments. Each `Link` preserves its other endpoint, options, and body.

The documentation declaration validates whether a source is an acceptable document. That admits the association; the exactly-one-document rule belongs to a criterion so it can consider the complete incoming set. Successful link validation does not establish satisfaction.

`criteria()` exposes the declaration's criterion objects. A criterion can retain shared declaration state and its own host-issued identity. Repeated exposure of the same criterion must not accidentally allocate a new logical identity. `buds()` exposes authored children and generated declarations, retaining optional child address components separately from identities and display names. For a generated child the flora builds the input tree and supplies it with the target kind path to the same host constructor. The host receives the declaration resource as the return value of the selected kind’s `instantiate` call.

> **`A-rust-sdk-declaration`**: **Rust declaration operations preserve graph contributions and child objects**
> Property: The SDK exposes the Rust declaration's identity, name, contents, incoming and outgoing contributions, criteria, and buds through the corresponding WIT operations. It preserves link metadata, child components, and the logical identities of retained objects. Link validation forwards the supplied context and its result without establishing criterion satisfaction.
> Authority: `R-rust-flora-sdk`; `R-verification-graph`
> - Criterion `values-and-links` [test]: Expose distinguishable contents, names, and incoming/outgoing links from a Rust declaration. Compare every endpoint, option, and body through host bindings, preserving direction.
> - Criterion `children` [test]: Return a retained criterion and both authored and generated buds. Call again and check logical identities remain unchanged for the retained objects, while child address components remain independent of display names.
> - Criterion `validation` [test]: Accept one link and reject another using Rust instance state and context reads. Observe the corresponding host decisions and error text; acceptance alone produces no satisfied criterion.

## Assessing criteria and inspecting other nodes

A criterion implements four operations:

```rust,ignore
trait Criterion {
    fn identity(&self) -> FreshId;
    fn name(&self) -> CriterionName;
    fn markdown(&self) -> Option<String>;
    fn assess(&self, context: &CheckContext) -> Result<Assessment, CheckError>;
}
```

The signatures here use synchronous notation; an asynchronous Rust surface and its dispatch strategy remain to be settled. The context is borrowed for the call. The SDK must not allow its host borrow to remain usable after the invocation ends.

For the running example, the deterministic part of `assess` queries `context.incoming_links(&self.owner)` and checks the number of documents. It returns an unsatisfied assessment when the count is wrong. When exactly one document is present, it can read that node or supply it as a primary agent input.

```rust,ignore
let links = context.incoming_links(&NodeId::Fresh(self.owner.clone()))?;
let contents = context.read(&links[0].node_id)?; // after checking cardinality
```

`read` returns outline source, serialized declaration contents, or the complete JSON evidence record of a satisfied criterion. Cross-flora reads use the host's shared identities and do not expose another flora's Rust objects. Criterion reads assess on demand when needed and propagate unsatisfied prerequisites as errors. Deterministic code can parse the returned text according to the producer's contract.

The host records primary selections and additional observations independently of citations. The SDK preserves that recording for both deterministic and agentic checks. Which observations trigger invalidation remains a shared policy question; the Rust wrapper does not choose that policy.

> **`A-rust-sdk-inspection`**: **Rust assessments use the host's tracked inspection context**
> Property: SDK reads and link queries delegate to the supplied check context, preserving observations, complete criterion evidence, and typed host errors across flora. The context borrow cannot be used after its invocation. A criterion returns its own assessment independently of whether it invokes an agent.
> Authority: `R-rust-flora-sdk`; `R-verification-graph`
> - Criterion `lookup-views` [test]: Through Rust wrappers, resolve a unique name and an explicit path, enumerate duplicate names, and inspect a foreign declaration view. Preserve lookup errors and tracked reads; reject use after the issuing scope ends.
> - Criterion `cross-flora-read` [test]: Read outline source, a declaration from another flora, and a satisfied prerequisite's evidence through Rust. Compare the returned contents with the host values and inspect the host's observation record, including an uncited read.
> - Criterion `edge-observations` [test]: Query empty and nonempty incoming/outgoing sets. Preserve endpoints, options, bodies, and observations of both the selection and supplied contents when used as primary inputs.
> - Criterion `borrow-scope` [test]: Exercise the supported Rust API's lifetime protections, including compile-fail cases where applicable, and attempt use after the host invocation through the boundary. No expired context access succeeds.
> - Criterion `deterministic` [test]: Run a deterministic criterion with agent access unavailable. Observe its expected satisfied or unsatisfied result without an agent request.

## Looking up declarations

`BloomContext` wraps the host inspection service. `resolve_bloom_declaration_path` accepts an explicit path or a unique project-wide name, while `find_declarations_named` returns all matches. Both return `DeclarationView` wrappers rather than Rust trait objects owned by another flora. Views expose identity, name, flora/kind, optional source/tree, contents, and criterion identities. `CheckContext::bloom()` yields an inspection context whose searches and reads are tracked for that assessment. Use `CheckContext::read` to require a criterion result.

The host rejects view access after the issuing context expires. SDK lifetimes should make that misuse difficult, but do not replace host enforcement. An incomplete index is a distinct error during construction; forward references must not be mistaken for missing declarations. The SDK preserves missing, ambiguous, and unavailable outcomes.

## Typed agent answers

The author describes the answer using a Rust type:

```rust,ignore
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
struct ExplanationAnswer {
    explains_setting: bool,
    explanation: String,
}
```

The typed request has the shape `context.ask::<ExplanationAnswer>(request)`. The SDK generates the response schema with `schemars`, supplies it in the WIT request, and deserializes the JSON answer using Serde. The author supplies the instructions, prompt, and primary input selections. Explicit nodes and nodes selected through links are read through the host's observation-tracking context.

The reply contains the typed answer and an opaque conversation token. The author can inspect the answer, send corrective feedback using the token, and receive another answer of the same type from the same conversation. Revision retains the original response schema. A schema-valid answer can still be substantively wrong; the criterion implementation decides whether to revise it and whether the obligation is satisfied.

The proposed typed call pattern keeps the answer type across revisions:

```rust,ignore
let mut reply = context.ask::<ExplanationAnswer>(request)?;
if reply.answer.explanation.trim().is_empty() {
    reply.answer = context.revise(
        &reply.call,
        "Explain which part of the document supports your answer.",
    )?;
}
context.finalize(reply.call)?;
// Use reply.answer to construct this criterion's Assessment.
```

A typed token such as `AgentCall<ExplanationAnswer>` can associate the Rust result type with the opaque WIT conversation ID. The host still enforces context scope and finalized-token rejection; the token is not a graph identity. If schema generation or deserialization fails, the SDK reports an error and does not fabricate an answer.

Finalization releases the conversation's resources. It neither writes evidence to disk nor establishes criterion satisfaction. The host retains observations for the enclosing assessment, independently of the answer's citations. The criterion returns its assessment after finalizing its agent calls; failure cleanup releases outstanding conversations.

> **`A-rust-flora-sdk`**: **Rust flora preserve the component contract through typed host calls**
> Property: The Rust SDK lets an author implement a flora component and make typed agent requests using `schemars` and Serde. It generates the requested answer schema, decodes initial and revised answers into the requested Rust type, preserves host errors and conversation identity, and leaves criterion satisfaction to the flora. Finalization only releases conversation resources; it does not persist evidence or decide satisfaction.
> Authority: `R-rust-flora-sdk`
> - Criterion `component` [test]: Build a small Rust flora with one declaration and criterion, load it through the Bloom host, instantiate the declaration, and invoke its criterion through the WIT interface. Check its identity and assessment against the fixture's expected values.
> - Criterion `typed-answer` [test]: Request a Rust answer type containing a boolean and string. Inspect the schema sent to a controlled host and decode a matching response. Reject malformed JSON or a response that cannot deserialize into the type without producing a successful typed answer.
> - Criterion `revision` [test]: Submit corrective feedback after the first answer. Observe the same conversation token and original schema, then decode the revised answer into the same Rust type. Preserve an invalid-token error from the host.
> - Criterion `assessment-authority` [test]: Return a well-formed agent answer that claims success, then have the flora reject it. Observe the flora's unsatisfied assessment rather than satisfaction inferred from the agent answer.
> - Criterion `finalization` [test]: Finalize a conversation and check that its resources are released, its retained observations remain available, and no evidence write or criterion-result transition occurs. Exercise early assessment failure and verify outstanding conversation cleanup.
> - Criterion `host-errors` [test]: Fail a primary input read with an unsatisfied prerequisite and another with a missing node. Preserve the distinct host errors through the SDK; neither becomes an answer or a satisfied assessment.

## Presenting a declaration

`contents()` gives assessments a serialized description. `render()` supplies a reader-facing fragment and any page resources. The SDK exposes the formats, resources, initialization, and errors from the shared [presentation contract](../presentation.md).

```rust,ignore
fn render(&self, request: &RenderRequest) -> Result<Rendered, RenderError> {
    match request.output {
        Format::Markdown => Ok(Rendered {
            body: Content::Markdown(self.description.clone()),
            resources: vec![],
            initialize: None,
        }),
        Format::Html => Err(RenderError::UnsupportedFormat(Format::Html)),
    }
}
```

A richer flora can return stylesheets, scripts, and an initializer scoped to the request's occurrence ID. Rendering takes no check context and does not require the criterion to pass.

> **`A-rust-sdk-presentation`**: **Rust rendering preserves fragments and page resources**
> Property: The SDK forwards render requests and results without losing format, occurrence ID, resource definitions, dependencies, initialization, or rendering errors. Serialized assessment contents remain a separate operation.
> Authority: `R-rust-flora-sdk`; `R-declaration-presentation`
> - Criterion `render-values` [test]: Render a Rust fixture in both formats with distinct occurrence IDs, including page resources and an initializer. Compare every field through the host bindings and preserve unsupported-format errors.
> - Criterion `separate-contents` [test]: Return different assessment contents and rendered fragments from one declaration. Read and render it while verification is unavailable; observe the appropriate value from each operation without assessing a criterion.

## Testing a flora

Flora authors test their Rust domain logic directly with ordinary unit tests. Tests of host-dependent behavior need a controlled directory, graph, and agent responses. The exact fixture API is open, but it must exercise the same host-service semantics rather than replacing tracked reads with unobserved strings.

Boundary tests also build the example as a component and load it through Bloom. They check discovery, construction, identities, graph contributions, deterministic results, typed agent revisions, and presentation. Native unit tests alone do not establish that the generated bindings preserve those operations. These tests are distinct from the [project test adapter](rust-testing.md), which runs the CLI against a user's Bloom project.

## Remaining Rust API choices

The host's ownership of identity allocation is settled. What remains is the ergonomic surface: SDK crate and export-helper names, shared Rust handle types, trait defaults, grammar and parse helpers, async dispatch, error types, and test fixtures. The chapter's sketches do not decide those choices implicitly. In particular, defaults for link validation must not silently admit associations a kind intends to reject.

Automatic conversation cleanup on Rust drop remains open. Explicit finalization releases resources, while assessment failure triggers host cleanup. The evidence persistence and invalidation policies belong in the shared verification design. Once the Rust spellings are settled, assemble these fragments into a complete, buildable documentation flora and use it for the boundary tests above.

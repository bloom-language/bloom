# Requirements

> **`R-rust-flora-sdk`**: **Flora authors can implement components and typed agent assessments in Rust**
> Statement: Provide a Rust SDK in which authors implement ordinary traits for flora, kinds, declarations, and criteria while the SDK hides generated WebAssembly bindings and resource tables. Expose host-provided identity allocation, parsed inputs, graph operations, assessment, presentation, and typed agent requests whose JSON Schema is generated with `schemars` and whose answers are deserialized with Serde. Support revision and resource finalization while preserving host errors and leaving criterion satisfaction to the flora implementation.
> Source: The language-integration design and the agreed typed wrapper around the WIT agent protocol.

> **`R-project-sources`**: **Authors choose where Bloom reads the project’s declarations**
> Statement: Accept standalone Bloom sources, Markdown sources, and Bloom sections in Rust `//` and `///` comments under configured source directories, interpreting each discovered file once using its nearest enclosing manifest. In standalone files, authors can mix bare declarations with directives selecting a flora or kind, add line comments, and document individual declarations. Use blank lines outside balanced groups and opaque literals to separate bare declaration paragraphs, keeping more deeply indented continuation lines with the paragraph they follow, in standalone files and in unqualified Bloom sections in Markdown or Rust comments. The unqualified opener is not permitted in standalone Bloom files. When a section names a flora or a kind, its selected grammar determines the declaration boundaries. Bloom sections cannot nest.
> Source: The project layout centered on `Bloom.toml`.

> **`R-flora-build`**: **Projects can build and reproduce their own selection of flora**
> Statement: Let authors select registry flora and local workspace flora in `Bloom.toml`, including dependencies inherited from the outer workspace. Use the flora name as the manifest key and require it to match the component’s exported name. Default registry package names to `flora-<name>` and allow an explicit package override. Resolve the selection in a disposable mirror and share its resolution in `Bloom.lock`. Build authored local flora in their own Cargo workspace.
> Source: The Rust-first flora build design with a disposable Cargo workspace and a project-owned lockfile.

> **`R-bloom-entry-points`**: **Readers and agents can use Bloom in their existing workflows**
> Statement: Make Bloom available as an mdBook integration, an MCP server with installation guidance, and a command-line checker and evidence utility with guidance for agents. Provide a small Rust test adapter that locates or installs a compatible CLI and runs the same check.
> Source: The proposed `bloom` executable and the `habeas` evidence workflow.

> **`R-workspace-inspection`**: **Authors can explore how Bloom reads their workspace**
> Statement: Make project source the starting point for Meta in `bloom serve`. Authors can browse workspace files, navigate the current file by outline and start at a project-defined directory, file or outline item. A directory selection leaves the main area empty. The default selection is the workspace root. They can search and filter top-level declarations, inspect each declaration’s selected parse alongside its original source, and follow links into the kinds and contexts supplied by loaded flora. Authors can browse loaded vocabulary and read each exported grammar before Bloom discovers or parses any source. Inspection must work independently of verification and flora-specific presentation.
> Source: Developing independently authored grammars against examples in the current workspace.

> **`R-inspection-parity`**: **Agents can inspect everything authors see in Meta**
> Statement: Make all workspace information and relationships exposed by Meta available programmatically so an author and an agent can investigate the same interpretation of the same workspace.
> Source: An author and an agent debugging a nested declaration together.

> **`R-markdown-specification`**: **Authors can explain a design alongside the declarations that specify it**
> Statement: Let authors embed Bloom declarations in Markdown, with kind inference and an optional flora or kind selector. Preserve the distinction between explanatory prose and intent expressed inside a declaration. Let any declaration list end with a file-local named extension point and let authors append contributions across passages and files using `:in`. Contributions belong to the destination owner, ordered by lexical source path and then source position.
> Source: The design of Markdown as Bloom’s authoring surface.

> **`R-flora-vocabulary`**: **Flora authors define the vocabulary of a specification**
> Statement: Bloom must let authors specify a system using declarations whose syntax, relationships, and validation criteria come from kinds supplied by flora plugins. Every program has access to the core flora, its named requirements, its `flora`, `context`, and `declaration-kind` declaration kinds for specifying flora implementations, and its `#code` context. Authors can provide their own flora without changing the Bloom executable.
> Source: Bloom's design as a metastructure for specification, with declaration vocabularies defined by WebAssembly components.

> **`R-blossoming`**: **Flora authors can express one kind in terms of others**
> Statement: Let a flora author define a desugaring for any kind that needs one while leaving other kinds usable on their own. Preserve all forms together so the criteria of each kind can be checked on its own declarations.
> Source: The Bloom design choice that blossoming is an optional capability of a kind.

> **`R-cross-flora-contexts`**: **Flora authors can open a grammar context to declarations from other flora**
> Statement: A flora opens a declaration list by choosing a context. Another flora can contribute matching kinds without editing the enclosing parser. Bloom invokes each eligible component and returns host declaration handles. Core contributes quoted intent to requirement and function bodies.
> Source: The design of `paragraphs[#context]` as a context shared across flora.

> **`R-verification-graph`**: **Bloom verifies programs through a graph of observable subjects**
> Statement: Preserve declarations, outline items, labeled relationships and criteria in the verification graph. The host records the observations each check makes so Bloom can determine when its result remains applicable.
> Source: The [trust-but-verify](https://crates.io/crates/trust-but-verify) model of criteria, evidence and tracked observations.

> **`R-rust-declaration-intent`**: **Authors can specify Rust declarations at mixed levels of detail**
> Statement: Let authors use Rust declaration syntax for the structure they know and intention expressions for details they want to describe in words. Function bodies admit both intent expressions and items supporting the core flora’s `#code`. Let a Rust source comment identify the Bloom declaration implemented by a struct.
> Source: The Rust flora design for combining top-level Rust declarations with natural-language specification.

> **`R-field-coverage`**: **Authors control whether a struct specification is exhaustive**
> Statement: Account for every implementation field by default. Allow authors to admit extra implementation fields with an explicit trailing `..`.
> Source: The `Character` design discussion, where adding a cached hash raised the question of which fields the specification covers.

> **`R-specification-latitude`**: **Authors can constrain a system without specifying every detail**
> Statement: Let declarations combine precise structure and prose, preserving the choices they leave open. Verify the properties expressed by each kind, including its explicit coverage rules, rather than inventing a fully specified implementation.
> Source: The introductory `Configuration` example and the distinction between a specification and the artifacts it constrains.

> **`R-core-requirements`**: **Every project can state named requirements in Markdown**
> Statement: Supply a core declaration kind written `req name` with a required braced paragraph list and a verification obligation. Admit Markdown intents and declarations supporting `#core.requirement-body`. Keep the named declaration distinct from the intent expression used as its body or within other declarations.
> Source: The requirement-body discussion chose braces for extensibility and ordinary paragraph rules for multiple intents.

> **`R-verification-workflow`**: **Authors can establish and revisit declaration obligations through evidence**
> Statement: Distinguish declarations, their criteria, candidate evidence, and assessed results. Let authors review evidence files with their project, author evidence explicitly, and check its applicability to current declarations and subjects. A completed assessment is satisfied or unsatisfied. Insufficient support yields an unsatisfied result with suggested changes identifying the additional information needed. Any unsatisfied criterion prevents a successful program check.
> Source: The spec-driven development walkthrough, trust-but-verify evidence workflow, and CLI/test-suite integration.

> **`R-declaration-presentation`**: **Readers can view declarations in their surrounding documents**
> Statement: Let each declaration kind present its instances as Markdown or HTML and declare needed styles and scripts. Hosts must compose those presentations into pages with shared resources and per-occurrence initialization, or report incompatibility. Rendering must work independently of verification evidence and results.
> Source: Embedding Bloom declarations in mdBook, including diagrams that require page-level resources.

> **`R-declaration-links`**: **Artifacts can identify the declarations they support**
> Statement: Let `{bloom:link}` directives in Markdown and source comments link existing owning outline nodes to declarations through explicit file paths and declaration paths, defaulting to workspace-relative resolution with `./` and `../` opting into resolution relative to the referring file. Support colon and backtick directive fences and an equivalent shorthand with the reference between backticks for links with no options or body. Preserve each link’s source NodeId, options, and body and ask the target declaration instance to validate the association during loading with host access to the source. Keep satisfaction of the declaration’s criteria a separate question. Allow a bare declaration name when it has exactly one match across the project, and provide separate lookup returning all declarations with a given name. Expose host-owned inspection views rather than resources owned by other flora. Allow references to addressable products of blossoming without requiring source text for those products.
> Source: The configuration correspondence example and the design discussion of paths, escaping, fenced links, and blossomed children.

## Design decisions

> **`D-declaration-addresses`**: **Keep declaration addresses distinct from artifact outline selectors**
> Choice: Use either a bare name with exactly one project-wide match or a file path including its extension, a colon, and a dotted declaration path. Paths are workspace-relative unless prefixed with `./` or `../`, which select the referring file’s directory. Bloom names, option names, and declaration-path components match `[A-Za-z_][A-Za-z0-9_-]*`. Backslash escapes the next character. Blossoming extends a parent’s declaration path with stable child components. List contributions are buds addressed beneath their destination owner, not roots in the contributing file; retain their physical source locations separately. Keep declaration nodes distinct from outline nodes, whose addresses use artifact paths and language-specific selectors.
> Requirements: `R-declaration-links`; `R-verification-graph`; `R-blossoming`
> Rationale: A reference exposes the source file directly and can identify source-free blossoms. Declaration identity does not depend on fitting a language’s outline-selector model.
> Alternatives:
> - Derive dotted namespaces from filenames or let authors configure namespace roots. This adds naming rules and configuration before the project needs them.
> - Give every declaration an outline node. Synthesized declarations and blossom paths need identities without source spans or language selectors.
> Reconsider when: File moves or cross-workspace references require an explicit abstraction beyond workspace-relative source paths.


> **`D-host-mediated-resources`**: **Let flora return local implementations and existing host handles together**
> Choice: For a mediated resource `x`, Bloom supplies `x` and the component exports `flora-x`. An outgoing `flora-x-child` is either `local(flora-x)` or `wrapped(x)`. On first traversal Bloom wraps each local occurrence in its owning component, retains existing host handles, and caches the result in order. Other flora see only `x`. Resource ownership follows the Component Model. A flora needs no ID allocation, registration callback or separate handle table.
> Requirements: `R-flora-vocabulary`; `R-cross-flora-contexts`; `R-workspace-inspection`
> Rationale: A flora can construct children directly from its own data and reuse children produced by other flora without reparsing or exposing private resources. Returning two local occurrences creates two objects even when they have equal names and contents. To refer to one object repeatedly, return clones of a wrapped handle.
> Alternatives:
> - Require every child to pass through a parser. This forces a flora to serialize an object it has already built.
> - Register guest objects by number and retrieve them later. This duplicates resource lifetime management and introduces an interval in which the host cannot use the object.
> Reconsider when: A flora needs to share a directly constructed local object across independent edges before it can obtain a wrapped handle.

> **`D-flora-parsing`**: **Let each flora parse its own declarations**
> Choice: Bloom fixes paragraph boundaries, tries eligible Wasm kinds on the same immutable source and selects a unique complete result. Each kind may decline, recover a partial declaration, or supply a complete declaration. The host wraps the result, preserving its syntax, properties, diagnostics and buds.
> Requirements: `R-workspace-inspection`; `R-flora-vocabulary`
> Rationale: A flora can retain native parser state. Fixed boundaries allow independent parsers to compete without composing their grammars or transferring internal trees.
> Alternatives:
> - The earlier host compiled every documented grammar with Tree-sitter. That required a common parsing technology and a second representation of every parse at the component boundary.
> Reconsider when: A new source format requires cooperation between parsers to determine a declaration’s extent.

> **`D-flora-grammar-format`**: **Exchange kind grammars as Bloom-defined JSON**
> Choice: A kind may supply Tree-sitter `grammar.json` for documentation. The reserved symbol `paragraphs[#core.code]` describes a list using a named context. The component chooses its own parser and explicitly delegates embedded source to Bloom. A build helper can evaluate trusted JavaScript grammars before packaging.
> Requirements: `R-flora-vocabulary`; `R-cross-flora-contexts`
> Rationale: A flora author can express a context at its use site. The component can transmit a single grammar value before it knows which other flora will supply matching items.
> Alternatives:
> - A side table pairs placeholder rule names with separately encoded context references. Authors or tooling would need to keep the two in sync.
> Reconsider when: A new composition feature cannot be expressed unambiguously through a reserved symbol reference.

> **`D-presentation-resources`**: **Separate declaration content from page resources and initialization**
> Choice: Present declaration instances through a requested-format operation that returns a content fragment, keyed resource definitions, and optional per-occurrence initialization. The host assigns occurrence IDs, deduplicates equal resource definitions, rejects conflicts, orders dependencies, and assembles the page. The operation has no verification context.
> Requirements: `R-declaration-presentation`
> Rationale: Multiple diagrams can share a library while initializing distinct DOM roots. Host assembly can support Markdown and HTML targets without making every flora own the surrounding document or run verification.
> Alternatives:
> - Return a complete HTML document for each declaration. This does not compose into an existing chapter.
> - Embed all styles and scripts in every fragment. This duplicates shared libraries and hides version conflicts and initialization ordering from the host.
> Reconsider when: A supported target needs presentation resources that the fragment/resource/initialization split cannot express.

> **`R-grammar-vocabulary`**: **Authors describe Bloom grammars with declarations**
> Statement: The core flora supplies an EBNF-esque grammar vocabulary with terminal and nonterminal buds, enough to describe Tree-sitter grammars and Bloom-specific embedding. Every kind can be used as an implicit context accepting that kind. Support singular declaration embedding, declaration lists, and line or delimited-block Markdown with common indentation removed. Grammar boundaries do not redefine Bloom's outer paragraph segmentation.
> Source: Self-specification of the grammar declaration kind and Markdown-bodied Anchorbook records.

> **`R-anchorbook-vocabulary`**: **Anchor Book records participate in Bloom without losing their obligations**
> Statement: An Anchorbook flora supplies anchor, requirement, and decision kinds with Markdown bodies interpreted by the flora. Preserve record names, properties, authorities, and executable verification obligations. Anchors expose a well-formed criterion for authority resolution and authority-kind checks, along with their written criteria. Reading a record or rendering it does not satisfy those criteria.
> Source: Bootstrapping the Bloom book using its own declarations.

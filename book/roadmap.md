# Bloom authoring and verification

**Roadmap identifier:** `bloom-authoring`

## Goal

An author can explore a workspace through `bloom serve`, write a named requirement or a structured declaration, inspect and check its evidence through the CLI and a Rust test, and present the declaration in an mdBook.

The Book defines that system in the present tense. This roadmap records the implementation work and evidence needed to realize it. The [vocabulary browser](working-on-bloom.md#run-the-vocabulary-browser) runs with prebuilt components. The example editor is a scoped experiment under the second milestone.

## Milestone 1. Browse loaded flora with `bloom serve` {#bloom-browse-flora}

**Identifier:** `bloom-browse-flora`

**Outcome:** Run `bloom serve` in a sample workspace with no authored declarations. Browse core, Rust and Mermaid, inspect the grammar exported for a Rust function, and follow its body context to discover Mermaid’s flowchart kind.

**Status:** Complete

**Dependencies:** None. Define the discovery subset of WIT as part of this milestone. Use three locally built WebAssembly components. Source discovery, parser generation, parsing and declaration instantiation can all wait.

**Design basis:** [Component interface](component.md), [Kinds and flora](flora.md), [Workspace exploration](inspection.md) and [the inspection discussion](design-documents/reading-and-checking.md#exploring-a-workspace-together).

**Tasks**

- [x] Define a discovery-only WIT world from the draft. Expose flora names, context definitions and options, kind handles, supported contexts and `grammar-json`. Require no declaration constructors, verification, prompting or rendering hooks.
- [x] Build and load independent core, Rust and Mermaid components. Have core define `#core.code`, the Rust function grammar reference it and the Mermaid flowchart kind support it.
- [x] Serve the loaded vocabulary through a structured interface and Meta. Link kind and context pages in both directions and display each exported grammar rule by rule.

### Completion criteria

#### Inspect the components before writing a declaration {#bloom-browse-flora-vocabulary}

Start the command without a source scan. Compare the three components’ exports with the browser and programmatic results. Follow `rust.function` → `#core.code` → `mermaid.flowchart` and check the reverse relationships. Change a rule in a sample component, rebuild it and restart the server. Both views must show the revised rule without changing the host.

- **Anchor coverage:** [A-flora-component](component.md#A-flora-component) · `discovery` — Full; [A-vocabulary-exploration](inspection.md#A-vocabulary-exploration) · `catalog`, `grammar`, `contexts` — Full; [A-inspection-parity](inspection.md#A-inspection-parity) · `vocabulary` — Full.
- **Evidence:** Passed on macOS arm64 with Rust 1.99.0 and Chromium, using the local implementation based on `f0e0016`. The [prototype checks](working-on-bloom.md#check-the-prototype) include `tests/explore.cjs`, which compared the five sample grammars with the API and browser, visited kind and context pages, and followed the function → code → flowchart path in both directions. Replacing only the Rust component changed the displayed and returned keyword from `fn` to `fun`. The replacement also exercised same-named kinds and contexts across flora and a required option. Rust tests covered unresolved references, literal text and singleton context membership. Formatting and Clippy passed.

### Completion record

Complete for local vocabulary discovery and inspection in the working tree. The test loaded the components in different orders without scanning source. The discovery world and guest helper cover only this prototype. Parser construction, declaration handles and manifest-driven builds remain open in later milestones.

## Milestone 2. Explore declarations from WebAssembly flora {#bloom-explore}

**Identifier:** `bloom-explore`

**Outcome:** An author and an agent can explore examples parsed by core, Rust and Mermaid components through `bloom serve` and trace a nested flowchart to the vocabulary that admits it.

**Status:** In progress

**Dependencies:** Extend `bloom-browse-flora` with declaration construction. Agree on the parsing subset of the WIT draft and the selected tree representation, including embedded kinds and source mapping. Start with local components and standalone files. Coordinate embedded source coverage with `bloom-sources`. Verification, prompting and custom rendering are independent of this prototype.

**Design basis:** [Workspace exploration](inspection.md), [Component interface](component.md), [Kinds and flora](flora.md), [Parsing](parsing.md) and [the inspection discussion](design-documents/reading-and-checking.md#exploring-a-workspace-together).

**Tasks**

- [x] [Try a typed example](inspection.md#try-an-example) against a selected kind and inspect its syntax tree or recovery nodes.
- [x] Dispatch source to Wasm parsers and inspect partial results, token captures, properties and shallow diagnostics.
- [x] Wrap local declarations on demand and reuse host handles across properties, syntax and buds.
- [x] Parse each paragraph independently. Follow explicit syntax edges and inspect generated buds in their own source.
- [x] Run single-file examples through the CLI library in isolated, editable [Rust fixtures](working-on-bloom.md#test-a-single-example) with locally built components.
- [x] Expose the root list, source, trees and linked vocabulary through a structured interface and the Meta view for standalone files.
- [ ] Exercise the same navigation programmatically and in a browser, including embedded sources as discovery expands.

### Completion criteria

#### Inspect constructed examples {#bloom-explore-construction}

Follow a function’s guest-provided buds to their contents and back to the selected source. Distinguish parse errors from construction failures.

- **Anchor coverage:** [A-host-mediated-children](component.md#A-host-mediated-children) · `mixed-buds`, `local-occurrences`, `shared-wrapped` — Full.
- **Evidence:** `local_and_wrapped_children_share_one_inspection_graph` inspects the mixed bundle through the CLI. `eager_and_lazy_buds_preserve_identity` compares the cached wrappers and their owning component instances.

- **Anchor coverage:** [A-example-construction](inspection.md#A-example-construction) · `selected-input`, `dispatch`, `expansion`, `parse-origin`, `bud-identity`, `provenance`, `bud-order`, `failures` — Full.
- **Evidence:** The Wasm test `eager_and_lazy_buds_preserve_identity` and integration fixtures in `tests/examples.rs` check parentage, generated errors, nested origins, syntax-only intents and partial recovery. The browser test reverses bud order while preserving syntax and exercises generated source navigation.

#### Trace an example to its Wasm flora {#bloom-explore-parser}

Change a parser in the component without changing the host or documented grammar. Exercise recovery and ambiguity through the same component interface.

- **Anchor coverage:** [A-example-parsing](inspection.md#A-example-parsing) · `optional-grammar`, `grammar-origin`, `independent`, `recovery`, `fidelity` — Full.
- **Evidence:** The browser test rebuilds the Rust parser to accept `fun` while the documented grammar still says `fn`. Core intent has no grammar. The CLI fixtures exercise complete, partial, ambiguous and unrecognized readings. The previous upstream Tree-sitter provenance task applied to the retired host parser.

#### Explore the same workspace together {#bloom-explore-meta}

Trace a function from the filtered root list through its nested parse and grammar to the shared context and Mermaid kind. Confirm that calling through the child’s host handle reaches the Mermaid instance. Compare the browser and programmatic results on the same fixtures.

- **Anchor coverage:** [A-workspace-exploration](inspection.md#A-workspace-exploration) · `roots`, `selection` — Full; [A-declaration-inspection](inspection.md#A-declaration-inspection) · `source`, `tree`, `independent` — Full; [A-vocabulary-exploration](inspection.md#A-vocabulary-exploration) · `kinds` — Full; [A-inspection-parity](inspection.md#A-inspection-parity) · `declarations`, `instances` — Full; [A-flora-component](component.md#A-flora-component) · `parsed-instance` — Partial: sample components and host forwarding. Broader coverage remains with `bloom-sources`.
- **Evidence:** The browser suite compares `inspect` with the workspace API, filters roots and selects a nested chart after multibyte text and CRLF. Embedded file discovery and qualified sequences remain open.

## Milestone 3. Read project declarations {#bloom-sources}

**Identifier:** `bloom-sources`

**Outcome:** A project can select flora and discover declarations in Bloom files, Markdown, and Rust comments, preserving their kinds, names, bodies, and source locations, resolving authored declaration references and validating shorthand and fenced incoming links through their target instances.

**Status:** In progress

**Current experiment:** Prepare one trusted manifest, discover standalone declarations with `paragraphs[#core.top-level]`, and use one snapshot for the CLI and Meta. See [Try a project](working-on-bloom.md#try-a-project). Nested projects have separate entry points and are skipped by the parent scan. Each selected section currently accepts one declaration.

**Dependencies:** Agree on the remaining workspace layout for nested manifests. Reconcile the parse snapshot schema and grammar composition boundary described in the design discussions. Finalize NodeId encoding and host source-inspection operations required by link validation.

**Design basis:** [References and links](references.md), [Parsing](parsing.md), [Core requirements](core.md), [Kinds and flora](flora.md), [Configuration and build](configuration-and-build.md), and [Component interface](component.md).

**Tasks**

- [x] Load implicit core, resolve short registry names and package overrides, validate exported names, and build local and registry components for a single manifest.
- [x] Discover standalone roots and inspect their locations, trees, children and diagnostics.
- [x] Build the [source browser](inspection.md#A-source-browser) with Workspace, Declarations and Project navigation, a file outline and an optional `start-page`.
- [x] Run the `bloom-outline` Rust profile inside Wasm and inspect fingerprints, attachments, names and shallow diagnostics in Meta.
- [x] Discover declarations in Markdown provider regions and follow each root to its owning outline item.
- [x] Discover Rust comment regions and map stripped comment runs back to their original source ranges.
- [x] Outline Markdown sections and fenced examples with the standalone `markdown.file` provider.
- [x] Follow outline properties into Rust files and compose Markdown and Rust providers in the inspection snapshot.
- [ ] Combine nested manifests, inherited dependencies and local shadows in a shared mirror and lockfile.
- [ ] Read `.bloom`, `.md`, and `.rs` sources with nearest-manifest ownership and exclusions.
- [ ] Generalize selected sequences beyond balanced prefixes and support named list contributions.
- [ ] Collect host declaration handles for the authored roots discovered across configured files. Instantiate named core requirements and representative Rust declarations from their kind paths and input trees. Call each declaration through its host wrapper and check that the call reaches the component that created it.

**Review slices**

1. Discover declarations before resolving references. Start with fixtures for an empty manifest, undeclared Rust syntax, and the same ambiguous flowchart under bare, flora-only and kind-qualified selection. Test missing and unknown flora, unknown kinds, and a following declaration outside the selector’s scope.
2. Immediately follow discovery with references, lookup and incoming links. Start with paired shorthand and fenced fixtures. Test missing, ambiguous and malformed targets, invalid identifiers and escapes, undiscovered files, bad relative paths, incomplete lookup, missing owners, malformed options and delimiters, and rejected links. Check that code examples and strings create no links.

- [ ] Resolve bare, workspace-relative and file-relative references against the complete index and distinguish unique resolution from all matches.
- [ ] Extract shorthand and both fenced forms of `{bloom:link}`. Preserve the owning outline NodeId, options and body, and invoke target-instance validation without requiring criteria to pass.

### Completion criteria

#### Source forms and selection {#bloom-sources-source-forms}

Equivalent declarations in all supported source forms have the same meanings, with the expected manifest ownership and source diagnostics.

- **Anchor coverage:** [A-project-configuration](configuration-and-build.md#A-project-configuration) · `manifest`, `discovery-schema`, `flora-requirements`, `exported-name`, `workspace-flora` — Full; [A-project-sources](configuration-and-build.md#A-project-sources) · `discovery`, `source-forms`, `nested-ownership`, `excluded-files` — Full; [A-declaration-paragraph](parsing.md#A-declaration-paragraph) · `extent`, `indented-continuation`, `balance`, `comment-extent`, `literal-extent`, `unique-reading`, `unqualified-section` — Full; [A-standalone-declarations](parsing.md#A-standalone-declarations) · `flora-selector`, `mixed-declarations`, `comments`, `rust-attribute` — Full; [A-markdown-declarations](parsing.md#A-markdown-declarations) · `selector-scope`, `sequence`, `nested-directive`, `fence-forms`, `surrounding-prose` — Full; [A-rust-comment-declarations](parsing.md#A-rust-comment-declarations) · `comment-forms`, `attachment`, `body-preservation`, `lexical-scope`, `section-boundary`, `source-location` — Full; [A-core-requirement](core.md#A-core-requirement) · `named-body`, `body-paragraphs`, `markdown-extent`, `declaration-boundary` — Full.
- **Evidence:** Partial. The working tree based on `5fe0bd8` exercises recursive discovery, an empty manifest, exclusions, source directory selection, disabled discovery, unavailable Rust, mixed declarations, duplicate anonymous roots, unconsumed source after parser recovery, and selector scope and errors in `tests/examples/workspace.rs`. The requirement fixtures check mandatory braces, paragraph separation, apostrophes, unmatched braces inside prose and multiple distinct intent nodes. Verification granularity remains open. `tests/examples/markdown.rs` exercises both fence forms, region ownership, selector scope, adjacent Rust declarations, malformed fences, opaque examples and original source locations. Selected sections try the flora on balanced prefixes ending at line breaks or closing braces. `tests/examples/rust_comments.rs` checks both comment prefixes and fence forms, mixed indentation, Rust lexical scope, attachment across outer attributes and doc comments, standalone directive errors, interrupted runs, and original diagnostic positions under LF and CRLF. Fully general sequence parsing, named list contributions and combined nested projects remain open.

- **Source browser evidence:** [A-source-browser](inspection.md#A-source-browser) · `navigation`, `entry-points`, `start-page`, `unavailable`. The workspace fixtures exercise manifest lookup and discovery boundaries. The browser suite checks directory selection, full-file navigation, sidebar modes, direct links and fallback.
- **Outline evidence:** [A-outline-providers](component.md#A-outline-providers) · `markdown-sections`, `composition`, `occurrences`, `selectors`, `hashes`, `fingerprints`, `recovery`, `regions`, `boundaries`. See `crates/bloom-outline/tests/rust.rs`, `tests/examples/outlines.rs` and the property navigation in `tests/explore.cjs`. These fixtures exercise display lookup and navigation through host outline resources. Link validation remains open.

#### Flora selection and instantiation {#bloom-sources-flora}

Selected local and registry flora build reproducibly and provide the vocabulary needed to instantiate authored declarations.

- **Anchor coverage:** [A-local-flora-paths](configuration-and-build.md#A-local-flora-paths) · `path-base`, `invalid-path` — Full; [A-flora-mirror](configuration-and-build.md#A-flora-mirror) · `generated-workspace`, `dependency-copy` — Full; [A-flora-build](configuration-and-build.md#A-flora-build) · `resolution`, `component-per-flora`, `independent-build` — Full; [A-flora-lock](configuration-and-build.md#A-flora-lock) · `first-build`, `restore`, `resynchronize` — Full; [A-declaration-kind](flora.md#A-declaration-kind) · `membership`, `optional-name` — Full; [A-flora-kinds](flora.md#A-flora-kinds) · `core-flora`, `grammar`, `tag-references`, `incoming-links`, `links-and-criteria` — Full; [A-flora-grammar-dialect](flora.md#A-flora-grammar-dialect) · `composition`, `symbol-scope`, `invalid-reference` — Full; [A-flora-component](component.md#A-flora-component) · `discovery`, `parsed-instance` — Full.
- **Evidence:** Partial. The workspace fixtures exercise local name rejection and path exclusions. Offline Cargo patches exercise default and overridden registry package names, repeat resolution and preservation of the prior lockfile on failure. They do not test a live registry download. The prototype builds local crates directly and uses a temporary registry manifest under `target/bloom`. Workspace inheritance, the full mirror and cross-manifest lock synchronization remain open.

#### References and source links {#bloom-sources-links}

Authored declaration references resolve independently of the referring file, and source links retain their owning outline nodes, options, and bodies.

- **Anchor coverage:** [A-declaration-reference](references.md#A-declaration-reference) · `workspace-path`, `local-path`, `identifiers`, `escaping`, `invalid-target` — Partial: authored root references; blossom suffix resolution belongs to later blossoming work; [A-flora-component](component.md#A-flora-component) · `validate-link` — Full; [A-incoming-links](references.md#A-incoming-links) · `shorthand`, `invalid-link`, `comment-owner`, `markdown-owner`, `fenced-content`, `literal-body`, `link-validation` — Full.
- **Anchor coverage:** [A-declaration-lookup](references.md#A-declaration-lookup) · `unique-name`, `all-matches`, `complete-index` — Full.
- **Evidence:** Pending. No reference resolver or comment-link extraction results recorded.

## Milestone 4. Check obligations with reviewable evidence {#bloom-evidence}

**Identifier:** `bloom-evidence`

**Outcome:** The introductory requirement workflow distinguishes declarations, candidate evidence, and checked results, and detects a violated obligation after implementation changes.

**Status:** Proposed

**Dependencies:** `bloom-sources`. Implement [tracked observations](verification.md#A-check-observations) in `bloom-tbv`. Agree on the evidence representation and applicability rules, and host validation-context operations. Resolve how multiple Rust prose criteria share one [field assignment](verifying-character.md#assigning-fields-and-assessing-intent).

**Design basis:** [Introduction](program.md), [Verification](verification.md), [Core requirements](core.md), [Rust verification](verifying-character.md), and [CLI](cli.md).

**Tasks**

- [ ] Map distinct declaration and outline nodes, relationships, and criteria into the verification graph. Pass resolved incoming links to declaration checks.
- [ ] Exercise one Rust function-body context with a flowchart child. Trace the kind path, input tree, and enclosing subject across components, then use the returned host declaration handle to inspect the flowchart.
- [ ] Implement evidence status and explicit candidate authoring with reviewable project files.
- [ ] Implement `bloom check`, current-subject assessment, and diagnostics showing suggested changes for unsatisfied criteria. Exercise missing evidence, a demonstrated violation, and a tool failure.
- [ ] Demonstrate a passing persistence requirement, then remove its storage write and detect the failure.
- [ ] Resolve comment-tagged Rust structs to their Bloom declaration paths, including missing and ambiguous correspondence.
- [ ] Demonstrate alternative representations and explicit field coverage for the Rust example.

### Completion criteria

#### Evidence and CLI workflow {#bloom-evidence-workflow}

The introductory command sequence works end to end and cannot pass solely because a declaration or candidate evidence exists.

- **Anchor coverage:** [A-rust-correspondence](verifying-character.md#A-rust-correspondence) · `tagged-struct`, `missing-or-ambiguous`, `tag-is-not-proof` — Full; [A-declaration-obligations](program.md#A-declaration-obligations) · `requirement-evidence`, `failed-obligation` — Full; [A-specification-latitude](program.md#A-specification-latitude) · `alternative-representations`, `explicit-coverage` — Full; [A-evidence-assessment](verification.md#A-evidence-assessment) · `unsupported-claim`, `changed-subject`, `changed-declaration`, `author-check-separation`, `scope` — Full; [A-cli-check](cli.md#A-cli-check) · `clean-project`, `exit-status`, `project-root` — Full; [A-core-requirement](core.md#A-core-requirement) · `assessment` — Full; [A-bloom-entry-points](cli.md#A-bloom-entry-points) · `evidence` — Full; [A-declaration-graph](verification.md#A-declaration-graph) · `nodes`, `labeled-edges`, `criteria` — Full; [A-declaration-graph](verification.md#A-declaration-graph) · `distinct-identities` — Partial: authored declaration and outline identities; source-free blossoms remain deferred; [A-flora-component](component.md#A-flora-component) · `check-context`, `enclosing-outlines`, `incoming-links` — Full; [A-incoming-links](references.md#A-incoming-links) · `verification-boundary` — Full.
- **Evidence:** Pending. No evidence-authoring or verification results recorded.

## Milestone 5. Check from a Rust test {#bloom-test-integration}

**Identifier:** `bloom-test-integration`

**Outcome:** `bloom_test::check()` runs the same checker as the CLI and integrates its failures with `cargo test`, including on machines without a preinstalled CLI.

**Status:** Proposed

**Dependencies:** `bloom-evidence`. Choose the CLI release source, supported platforms, managed cache layout, and crate-to-CLI version mapping before implementing installation.

**Design basis:** [Rust test adapter](integrations/rust-testing.md) and [development workflow](program.md#A-development-workflow).

**Tasks**

- [ ] Implement package-relative project selection and CLI invocation.
- [ ] Locate or install the exact required CLI without replacing user-installed tools.
- [ ] Handle concurrent installation and preserve installation/check diagnostics in test failures.
- [ ] Exercise the introductory integration test with passing, failing, and offline cases.

### Completion criteria

#### Equivalent tests and commands {#bloom-test-integration-equivalence}

The same project and CLI version produce equivalent outcomes through the command line and Cargo tests, without authoring evidence during either check.

- **Anchor coverage:** [A-development-workflow](program.md#A-development-workflow) · `equivalent-results`, `check-preserves-evidence` — Full; [A-rust-test-adapter](integrations/rust-testing.md#A-rust-test-adapter) · `existing-tool`, `missing-tool`, `wrong-version`, `failures`, `concurrent-install`, `workspace-project` — Full.
- **Evidence:** Pending. No adapter or installer results recorded.

## Milestone 6. Present declarations in a book {#bloom-presentation}

**Identifier:** `bloom-presentation`

**Outcome:** An mdBook chapter displays requirements and diagrams with their shared resources and separate initialization, without requiring a verification run.

**Status:** Proposed

**Dependencies:** `bloom-sources`; verification implementation is not a prerequisite. Prototype the mdBook transport for resource definitions and occurrence boundaries through HTML rendering. Agree on the adapter setup exposed to book authors before expanding the integration tutorial.

**Design basis:** [Presentation](presentation.md), [Component interface](component.md), and the [presentation discussion](design-documents/reading-and-checking.md#showing-declarations-in-a-book).

**Tasks**

- [ ] Implement the component `render` operation and Markdown/HTML results.
- [ ] Implement resource validation, deduplication, ordering, and occurrence initialization.
- [ ] Connect declaration expansion and final page assembly in the mdBook adapter.
- [ ] Verify a mixed requirement/diagram chapter, including conflicts, rebuilds, and load failures.

### Completion criteria

#### Complete page composition {#bloom-presentation-page}

The rendered book preserves surrounding prose and declaration content, loads shared dependencies once per page, and initializes each diagram in its own root.

- **Anchor coverage:** [A-declaration-presentation](presentation.md#A-declaration-presentation) · `formats`, `without-verification`, `instance-content` — Full; [A-presentation-resources](presentation.md#A-presentation-resources) · `shared-library`, `conflicting-definition`, `dependency-order`, `unsupported-resource`, `load-failure` — Full; [A-mdbook-presentation](presentation.md#A-mdbook-presentation) · `mixed-chapter`, `rebuild`, `unsupported-target` — Full; [A-core-requirement](core.md#A-core-requirement) · `presentation` — Full; [A-bloom-entry-points](cli.md#A-bloom-entry-points) · `mdbook` — Full.
- **Evidence:** Pending. No Bloom presentation runtime or mdBook adapter results recorded. Building this specification with Anchor Book checks its documents, not these criteria.

## Further work

Self-specification implementation must cover all criteria of `A-grammar-composition`, `A-markdown-grammar`, `A-anchorbook-records`, and `A-declaration-view`, plus SDK `lookup-views`. Before implementation, settle how constructors depending on complete project lookup can proceed during bud traversal, the selected-parse schema for singular and distributed children, Tree-sitter feature spellings and external-scanner integration, Markdown-block recognition by the independent cover grammar for bare declarations, and the Anchorbook evidence adapter. Preserve anchor IDs and executable obligations in a one-anchor migration pilot; verify record discovery and rendered links before mass conversion. Current tools run Anchor Book directly, not the Bloom flora runtime. No implementation evidence is recorded for these new obligations.


Core flora self-specification (`A-core-flora-specification`, all criteria) remains to be scoped. Define implementation correspondence, required versus optional context-option syntax, and the precise contexts for kind bodies before implementing it. Core grammar vocabulary and Anchorbook records now have dedicated design chapters; the remaining grammar feature spellings and evidence adapter still need implementation design.

Named-list assembly and navigation are deferred until the parse representation supports distributed source spans and the contribution-cycle policy is settled. Cover all criteria of [A-list-contributions](flora.md#A-list-contributions), `A-markdown-declarations` criterion `list-contribution`, and `A-mdbook-presentation` criterion `list-navigation`. These are design obligations with no implementation evidence yet.


The [Rust flora SDK](integrations/rust-sdk.md) remains to be scoped into implementation work, separately from the Rust test adapter. Settle the proposed trait surface, shared handles, parse helpers, async dispatch, export helper, and host-service test fixtures, then assemble the documentation flora into a buildable example. Cover all criteria of `A-rust-sdk-vocabulary`, `A-rust-sdk-construction`, `A-rust-sdk-declaration`, `A-rust-sdk-inspection`, and `A-rust-sdk-presentation`, along with `A-rust-flora-sdk` criteria `component`, `typed-answer`, `revision`, `assessment-authority`, `finalization`, and `host-errors`. The prototype helper in `flora/sdk` covers discovery and example construction with source slices, a parser cursor and request-local handles. The full SDK criteria remain unverified.

These milestones focus on the introductory author workflow. Full cross-flora item-list composition (`A-itemlist-context`, including `single-tag` selection of one context, rejection of boolean context expressions, and parent-supplied context values during child instantiation), blossoming (`A-blossoming` and `A-declaration-graph` criterion `verify-every-form`), the breadth of Rust/Mermaid/WIT kind verification, and MCP/agent entry points remain to be scoped into later milestones. Their existing design obligations are retained. Parsing and presentation prototypes must not claim those areas complete from a representative example.

Blossoming work also includes stable child address components and collision detection (`A-blossoming` criteria `child-addresses` and `child-collision`), source-free identities (`A-declaration-graph` criterion `distinct-identities`), synthesized constructor trees and host handles for generated children (`A-flora-component` criterion `blossom-products`), and reference resolution after expansion (`A-declaration-reference` criterion `blossom-path`, plus `escaping` and `invalid-target` for child paths). This remains deferred because the initial author workflow does not require expansion. Before scoping that implementation, resolve the [open questions](design-documents/references.md#open-questions) about authored nesting, externally unaddressable products, and fixed-point identity. No passing evidence is recorded for these obligations.

Explicit outline-region naming and a linked-region shorthand are outside Bloom’s scope and tracked in [habeas-codicem#77](https://github.com/nikomatsakis/habeas-codicem/issues/77). Existing Markdown outline containers suffice for the link milestone.

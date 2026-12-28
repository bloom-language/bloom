# From declarations to checks and presentation

The introduction needs to answer what it means to write a declaration and how an author demonstrates that it holds. Leading with paragraph parsing and plugin vocabulary delayed both answers. The [introductory walkthrough](../program.md) starts with a requirement, progresses to a partly specified Rust struct and a flowchart, then shows evidence authoring and checking. Parsing and component details have their own chapters. Its anchors state author-facing guarantees; the detailed anchors define the supporting contracts.

## Requirements and intent

A requirement gives a claim a name and a verification obligation. The quoted intent is the prose inside it. The same intent syntax can describe a field, type or function body without turning every prose fragment into a declaration.

We initially chose `req config ''...''` because intent delimiters already handle multiline Markdown and unmatched braces. That answered how to delimit prose but left no place to add a second item. The [core grammar](../core.md) now requires braces around `paragraphs[#core.requirement-body]`. There is no unbraced shorthand. The braces delimit the declaration and quotes delimit each intent.

One intent is typical. Two separately quoted paragraphs follow the ordinary list rules and belong to the same named requirement. A supporting flora can contribute another kind of paragraph without changing the core grammar. How verification reports individual intents remains open.

A specification and an artifact are not two disjoint parts of a project. A declaration can constrain implementation code or another declaration; many choices live only in the implementation. A requirement’s evidence identifies supporting subjects. Placement beside code does not silently select that code as the requirement’s subject.

## A check that fits development

Authors need both a direct command and a check in their test suite. `bloom check` establishes whether obligations hold using current subjects and evidence. Evidence authoring is an explicit operation that produces material to review. Calling a check must not silently write a justification that makes itself pass. For the persistence example, a missing restart test and an implementation that loses settings can both yield an unsatisfied assessment. The suggested changes tell the author which work would help in each case: supply evidence of persistence or repair the storage behavior.

The `bloom-test` crate is a small CLI launcher, rather than a second verifier embedded in every test binary. Each crate release selects an exact compatible CLI release, reuses it when available, and installs it into a managed cache otherwise. This avoids silently changing the checker when a user's global tool changes. The [Rust testing contract](../integrations/rust-testing.md) covers missing tools, offline failures, concurrent installation, and workspace project selection.

The book describes the system as it works. The [roadmap](../roadmap.md) records implementation gaps and pending evidence. A clear tutorial is part of designing the interface; it does not establish that the tutorial is implemented.

## Exploring a workspace together

A flora author can ask which kinds fit inside a Rust function before writing one. Starting the browser from a declaration alone would hide unused kinds and require a working parser to inspect its inputs. Meta therefore also starts from the loaded components. Showing the grammar they actually export lets an author spot a misplaced context reference before trying to parse an example.

How can a flora author and an agent tell whether Bloom read a nested declaration as intended? A rendered diagram can look right even when the enclosing function captured the wrong source range. The [Meta view](../inspection.md) exposes the host’s selected parse alongside the original file. It works even while the flora author is still developing the grammar and has yet to write a renderer.

The workspace lists roots so that an embedded chart does not appear to be a second top-level declaration. Its subtree remains visible inside the function. Linking the function to its kind and then to the context used by its body explains how an independently loaded diagram kind can participate. An agent can follow the same relationships programmatically without interpreting a screenshot.

Flora could eventually offer their own browsing experiences alongside Meta. How to refresh a selection after an edit, how to address a particular revision, and which protocol to use for programmatic access remain open.

## Showing declarations in a book

A reader should see the flowchart as a diagram and a requirement as its Markdown content. Asking the kind for a presentation is natural, but the method belongs on a declaration instance because it needs that instance’s content. A presentation must not depend on having checked the declaration first.

Returning HTML containing a script tag for every flowchart would repeat the runtime and leave conflicts invisible to the host. Instead the instance returns a fragment, separate resource definitions, and an optional initializer. The host gives each occurrence its own DOM root and aggregates resources. Two diagrams share one runtime but initialize separately. Two conflicting definitions under one logical resource key fail explicitly.

Markdown is the initial content format requested by the HTML mdBook integration; it can include HTML supplied by the flora. Dependencies travel separately through page assembly. A preprocessor alone cannot assume it controls the document head or the final root boundaries. The [presentation chapter](../presentation.md) defines the adapter’s required behavior, and the roadmap calls for an end-to-end mdBook prototype to establish the integration mechanism.

## Questions for implementation planning

The evidence file schema and validation-context operations must be reconciled with the selected trust-but-verify release. The existing shared field-assignment question remains: several Rust prose criteria must use one consistent assignment rather than independently claiming the same implementation field.

The mdBook adapter needs a concrete transport for occurrence markers and resource definitions through Markdown-to-HTML conversion. The tool installer needs a release source, cache layout, and package-to-CLI version mapping. These are prerequisites for the proposed implementation milestones; the user-visible outcomes and failure behavior are defined in the design.

## Resulting records

- Requirements — [R-workspace-inspection](../requirements.md#R-workspace-inspection), [R-inspection-parity](../requirements.md#R-inspection-parity), [R-specification-latitude](../requirements.md#R-specification-latitude), [R-core-requirements](../requirements.md#R-core-requirements), [R-verification-workflow](../requirements.md#R-verification-workflow), [R-bloom-entry-points](../requirements.md#R-bloom-entry-points), [R-declaration-presentation](../requirements.md#R-declaration-presentation).
- Decisions — [D-presentation-resources](../requirements.md#D-presentation-resources).
- Anchors — [A-workspace-exploration](../inspection.md#A-workspace-exploration), [A-declaration-inspection](../inspection.md#A-declaration-inspection), [A-vocabulary-exploration](../inspection.md#A-vocabulary-exploration), [A-inspection-parity](../inspection.md#A-inspection-parity), [A-declaration-obligations](../program.md#A-declaration-obligations), [A-specification-latitude](../program.md#A-specification-latitude), [A-development-workflow](../program.md#A-development-workflow), [A-core-requirement](../core.md#A-core-requirement), [A-evidence-assessment](../verification.md#A-evidence-assessment), [A-cli-check](../cli.md#A-cli-check), [A-rust-test-adapter](../integrations/rust-testing.md#A-rust-test-adapter), [A-declaration-presentation](../presentation.md#A-declaration-presentation), [A-presentation-resources](../presentation.md#A-presentation-resources), [A-mdbook-presentation](../presentation.md#A-mdbook-presentation).

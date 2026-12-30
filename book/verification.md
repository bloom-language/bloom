# What does it mean to verify a program?

Bloom’s verification engine, `bloom-tbv`, represents a program as a graph. Each declaration corresponds to one declaration node, distinct from the outline nodes that identify artifact items. [Source links](references.md) connect outline nodes to declarations. A labeled link from one declaration to another becomes an edge with that label. The validation criteria supplied by the kind become criteria for the declaration.

> **`A-declaration-graph`**: **The verification graph preserves declarations, labeled links, and criteria**
> Property: Each Bloom declaration corresponds to one declaration node, distinct from artifact outline nodes. An authored declaration can have a source location without having an outline selector; a blossomed declaration can have neither source text nor a selector. Incoming source links preserve their owning outline node, target declaration node, and options and body. Each labeled link becomes an edge from the source declaration's node to the target declaration's node with the same label. Each validation criterion applies to its declaration in trust-but-verify. This holds for the original declaration and for every form reached through blossoming.
> Authority: `R-verification-graph`; `D-declaration-addresses`
> - Criterion `nodes` [test]: Map two distinct declarations of the same kind, one with several criteria. Check that each declaration maps to exactly one node and that the two nodes are distinct.
> - Criterion `distinct-identities` [test]: Embed a declaration in a Rust item’s comments and blossom it into a source-free declaration. Represent the Rust outline item and both declarations as three distinct nodes. Preserve a source link’s owning outline node, declaration target, and options and body without requiring a selector for either declaration.
> - Criterion `labeled-edges` [test]: Map two differently labeled links between the same declarations. Check both resulting edges for the expected source, target, and label.
> - Criterion `criteria` [test]: Map declarations with different sets of criteria. Inspect the criteria for each node and compare them with the criteria for its declaration.
> - Criterion `verify-every-form` [test]: Let A blossom into B and C, and B into D. Give each form a distinguishable criterion. Make the criteria for A and D fail and those for B and C pass. Verify the program and check that all four results are present on their respective nodes.

A single node can have several criteria. In the Rust flora, finding the implementation of `Character` and checking its field coverage are distinct questions about the same declaration. The Rust flora defines what counts as a match in each case.

A criterion can have a Markdown translation suitable for an LLM prompt. A flora can check a concrete condition directly in code and ask a model to assess a criterion that depends on the meaning of prose. [Verifying `Character`](verifying-character.md) shows both in one declaration.

## Verifying blossoms

Bloom checks each declaration’s criteria on that declaration’s unblossomed form. If its kind also supplies a blossom rule, Bloom applies the rule and follows the same process for each resulting declaration. For example, if A blossoms into B and C, and B blossoms into D, then A, B, C, and D all coexist in the graph. B has its own criteria even though it is both a product of A and the source of D. A failed criterion on A leaves B, C, and D with their own checks and results.

## Observations and reuse

> **`A-check-observations`**: **The host tracks what each check observes**
> Property: Bloom records lookups, result sets and reads through the check context. Reuse requires those observations to remain valid. A check can depend on the names of an item's children without reading their bodies.
> Authority: `R-verification-graph`; `R-verification-workflow`
> - Criterion `lookup` [test]: Record an empty lookup, add a matching item and check that the result needs reassessment. Repeat with a unique lookup that becomes ambiguous.
> - Criterion `granularity` [test]: Have one check list method names and another read the exact source of a method. Edit only that method's body. Only the source observation changes. Rename the method and check that the name list also changes.
> - Criterion `scheme` [test]: Change a provider's fingerprint scheme while retaining its digest. Require reassessment of a check that depended on that fingerprint.

## Evidence and checking

> **`A-evidence-assessment`**: **Checks assess evidence against the current declaration and subjects**
> Property: Evidence files identify the declaration and criterion they support, the subjects they cite, and the reasoning or observations offered as support. Bloom checks their applicability to the current declaration and subjects before relying on them. If the available support is missing, invalid, stale, or insufficient, the assessment is unsatisfied and lists one or more changes that would help establish the claim. Evidence authoring and checking are separate operations.
> Authority: `R-verification-workflow`
> - Criterion `unsupported-claim` [test]: Assess a persistence requirement with no evidence, with evidence that repeats the claim, and with evidence citing an unrelated function. Each assessment is unsatisfied and suggests relevant support, such as linking the storage implementation or supplying a restart test.
> - Criterion `changed-subject` [test]: Establish a persistence requirement using a save function and a restart test. Remove the storage write while retaining the old evidence. Check again and report it as unsatisfied with a suggested change addressing the missing write.
> - Criterion `changed-declaration` [test]: Strengthen a requirement from storing settings to retaining them after restart. Preserve evidence that only shows in-memory storage. Check that the strengthened claim requires new support.
> - Criterion `author-check-separation` [test]: Author candidate evidence for an unimplemented requirement. Verify that authoring does not mark the criterion satisfied and that a subsequent check still fails.
> - Criterion `scope` [test]: Supply valid evidence for one of two criteria on a declaration. Establish only that criterion; do not report the whole declaration or program as satisfied.

A declaration’s criteria turn its meaning into questions the verifier can assess. A concrete Rust field can be checked directly against its implementation. An intent may need an explanation identifying the relevant fields and why their representation meets the stated purpose. A requirement can draw on several artifacts or declarations.

Evidence files carry that explanation and its supporting references. They are project files that authors can inspect, edit, and version alongside source. The CLI reports the paths it reads or writes.

`bloom evidence author --all` asks the evidence author to prepare candidates for eligible criteria. It can report that it lacks sufficient support. Its output is reviewable evidence, not a successful verification result. `bloom check` assesses the project using the current declarations, artifacts, and evidence. It does not author or repair evidence as a side effect.

Each criterion returns one of the [component assessments](component.md#wit-draft):

| Assessment | Meaning |
| --- | --- |
| Satisfied | The check establishes this criterion for the subjects and evidence it assessed. |
| Unsatisfied | The check identifies a violation or lacks enough information to establish the criterion. Its suggested changes identify what to fix or what additional data to supply. |

A program check succeeds only when all applicable criteria are satisfied and discovery, parsing, linking, and checking complete without error. An operational failure that interrupts assessment is reported as a check error. A program with no declarations reports that it checked zero declarations; it supplies no evidence about artifacts it did not constrain.

### Revisiting evidence after a change

Evidence belongs to a particular obligation and supporting subjects. A change to either can require reassessment. A cached assessment is reusable only when the declaration, criterion implementation, supporting subjects, and evidence inputs on which it depends remain applicable. If Bloom cannot establish that applicability, it reassesses the criterion against the available support.

Checking an explanation is different from proving every property of the implementation. The [introductory walkthrough](program.md#how-bloom-declarations-are-verified) deliberately leaves representation choices open. Report the criteria actually checked, their subjects, and remaining gaps rather than treating a passing declaration as a claim about unspecified behavior.

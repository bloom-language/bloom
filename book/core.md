# Core vocabulary

Every Bloom project includes the core flora. Its vocabulary includes `flora`, `declaration-kind`, shared declaration contexts, and [grammar declarations](grammar.md), alongside `req`. It supplies the `spec-requirement` kind, written `req`, and the `code` context used by cross-flora item lists. A requirement gives prose a name and a verification obligation.

> **`A-core-requirement`**: **A named requirement preserves its Markdown and exposes a satisfaction criterion**
> Property: The core flora parses `req name` followed by a braced `paragraphs[#core.requirement-body]` list as a declaration of kind `core.spec-requirement`. The name identifies the requirement within Bloom’s declaration naming rules. Each quoted intent supplies Markdown. Preserve distinct intent paragraphs in source order without their delimiters. The declaration exposes a `satisfaction` criterion that assesses the requirement against evidence and its cited project subjects. Writing the requirement alone does not satisfy it. A quoted intent without `req` is not a standalone requirement declaration.
> Authority: `R-core-requirements`; `R-verification-workflow`
> - Criterion `named-body` [test]: Parse a braced `req config` with `''Store the configuration.''` on its own line and obtain name `config`, kind `core.spec-requirement`, the exact body `Store the configuration.`, and criterion key `satisfaction`.
> - Criterion `body-paragraphs` [test]: With only core loaded, parse two quoted intents separated by a blank line. Obtain one requirement with two distinct intent spans in source order. Reject the unbraced form and adjacent intents without a paragraph break. Add a kind supporting `#core.requirement-body` and check that its paragraph becomes a bud. Remove that support and reject the same input.
> - Criterion `markdown-extent` [test]: Parse a multiline requirement containing Markdown headings, lists, links, unmatched braces, and shorter runs of apostrophes. Preserve the body and end it only at the matching delimiter run. Reject an unterminated intent.
> - Criterion `declaration-boundary` [test]: Parse two blank-line-separated requirements in a `.bloom` file. Obtain two named declarations. With only the core flora loaded, reject a bare quoted intent as a top-level declaration, while continuing to admit intent in another kind’s grammar positions and item lists.
> - Criterion `assessment` [test]: Give a requirement evidence citing code and another declaration. Assess the stated claim against those subjects. Missing support or merely repeating either declaration does not establish satisfaction; evidence of an actual violation produces an unsatisfied assessment.
> - Criterion `presentation` [test]: Request Markdown and HTML presentations of the same requirement. Both show its name and Markdown content, preserving links and emphasis, without running its satisfaction check or asserting a verification status.

## Writing a requirement

```text
req config {
    ''The program must store the user's configuration.''
}
```

The spelling `req` selects the core kind. `config` names this declaration; it is not the kind’s name. An explicit selector can name the kind as `core.spec-requirement`.

Use one intent in the usual case. The braces are required. The body follows the [item-list rules](flora.md#item-lists) for `#core.requirement-body`. Start the first paragraph on a new line. A blank line between separately quoted intents gives one requirement with two intent paragraphs. A blank line inside a single quoted intent stays part of that intent. Other flora can contribute declaration kinds by supporting this context.

Longer requirements use the same intent syntax:

```text
req config {
    '''
    The program must store the user's configuration.

    - Saved settings remain available after an application restart.
    - Saving one user's settings does not overwrite another user's settings.

    The storage format may change; no particular representation is required.
    '''
}
```

An intent uses matching runs of two or more single quotes. Its body can contain Markdown and unbalanced braces. Choose a longer delimiter when the prose needs a shorter apostrophe run. The [outer grammar](parsing.md#quoted-intent) determines the extent; there is no separate triple-brace delimiter.

## Requirement and intent

A requirement is a declaration with a name and a criterion. An intent is prose inside a declaration. In `req`, it supplies the requirement’s content. In a Rust field, it describes the field or its type. Its enclosing grammar gives it meaning; it does not independently acquire a declaration name or graph node.

## Subjects and evidence

A requirement is checked in its Bloom project. The claim can concern implementation artifacts, other declarations, or their relationships. Evidence identifies the subjects that support that claim and explains the connection. The requirement’s name identifies the obligation, not an automatically selected implementation item.

For `config`, evidence could cite storage functions and a restart test. A requirement about consistency between two interface declarations could cite those declarations instead. Their existence alone does not prove the stated consistency. When the scope is ambiguous or the evidence is insufficient, the criterion is unsatisfied and suggests how to identify the intended subject or supply the missing evidence.

The core flora presents a requirement as its name and rendered Markdown. It uses no scripts or styles of its own. Evidence and verification status are separate views, described in [Verification](verification.md) and [Presenting declarations](presentation.md).

## Specifying a flora

The core flora supplies `flora`, `context`, and `declaration-kind` declaration kinds for specifying flora implementations. A flora body is a declaration list: context and kind declarations support its context, and the enclosing flora supplies its identity when constructing them. Authors can distribute that list through [named extension points](flora.md#extending-a-declaration-list).

```text
flora rust {
    context function-body {
        function: "The identity of the function being constrained";
    }

    declaration-kind struct {
        req exported {
            ''The flora exports a kind named struct.''
        }
    }

    …rust-declarations…
}
```

A context declaration describes the values available to declarations admitted in that context. A kind declaration describes the syntax and behavior required of a kind. Their bodies permit requirements that can later be supplemented with more precise declarations.

> **`A-core-flora-specification`**: **Core declarations specify flora, contexts, and kinds**
> Property: The core flora supplies `flora`, `context`, and `declaration-kind` declaration kinds. Contexts and kinds nested in a flora are buds of that flora declaration. Their verification checks the corresponding implementation exports and stated obligations; writing a specification alone does not establish conformance.
> Authority: `R-flora-vocabulary`; `R-cross-flora-contexts`
> - Criterion `vocabulary` [test]: With only the core flora, parse a flora containing a context with an option description and a kind containing a requirement. Preserve their names, descriptions, parent identities, and nested requirement.
> - Criterion `exports` [test]: Compare a specification with implementations that provide and omit the named context or kind. Report the missing exports as unsatisfied obligations; the presence of the specification alone never satisfies them.

# Describing grammars

Core's grammar vocabulary describes the syntax of Bloom declarations. It uses EBNF-esque expressions with Bloom-specific constructs for embedded declarations, declaration lists, and Markdown. Terminal and nonterminal declarations are buds of a grammar declaration. Tree-sitter grammar JSON is the component interchange representation; authors work with grammar declarations or the Rust SDK's grammar builders.

> **`A-grammar-composition`**: **Grammar declarations preserve ordinary rules and Bloom embedding semantics**
> Property: A grammar has an entry expression and optional named rules introduced by `where`. Sequence, alternatives, grouping, and repetition compose ordinary syntax. `:declaration(target)` embeds exactly one declaration; `:declarations(target)` embeds a Bloom declaration list. The target is a kind's implicit context or an explicit context. Embedded parses retain their selected kind until their owner instantiates them with context values. Ordinary repetition does not acquire declaration-list paragraph or extension-point behavior.
> Authority: `R-grammar-vocabulary`; `R-cross-flora-contexts`
> - Criterion `expressions` [test]: Parse fixtures using sequence, `|`, grouping, `?`, `*`, and `+`, checking accepted inputs and rejected counterexamples. Resolve named rules from `where`; report missing and duplicate rule definitions.
> - Criterion `embedding` [test]: Embed one declaration selected by kind and another selected by an explicit context. Reject zero declarations or an incompatible kind in a required singular position. Preserve selected kinds, trees, and parent-supplied values through instantiation.
> - Criterion `list-distinction` [test]: Compare ordinary repetition with `:declarations` in the same surrounding punctuation. Only the latter supplies Bloom paragraph separation, intent admission, and named extension points.
> - Criterion `child-kinds` [test]: Describe terminal and nonterminal child kinds through a `buds` list, with one definition contributed from a later passage. Expose both child kinds in the specified hierarchy without a separate module mechanism.

> **`A-markdown-grammar`**: **Markdown units preserve text while removing block framing**
> Property: `:markdown` consumes one line through EOL or an indented block introduced by `{` or `{{{` followed by a newline. A block ends at a matching `}` or `}}}` alone on a line at the opener's indentation. Remove the framing and the common indentation of nonblank content lines; preserve internal line breaks, blank lines, and relative indentation. `:markdown*` collects units into a Markdown body. Markdown content is opaque to declaration parsing.
> Authority: `R-grammar-vocabulary`; `R-anchorbook-vocabulary`
> - Criterion `line` [test]: Read ordinary and blank Markdown lines, including inline braces and apparent Bloom syntax. Preserve their text and line boundaries without creating nested declarations.
> - Criterion `blocks` [test]: Read blocks with each opener and its matching closer. Reject missing or mismatched closing delimiters. A closer indented deeper than the opener remains content; a matching standalone closer at the opener's indentation ends the block.
> - Criterion `dedent` [test]: Read equivalent blocks with different common indentation and obtain identical Markdown. Preserve a nested list or code example's additional indentation and blank lines. Empty blocks yield empty content.
> - Criterion `units` [test]: Combine single lines and delimited blocks under `:markdown*`. Remove only structural framing and indentation, preserving the ordered content and its line separation.

## A grammar specifies its entry expression

```text
grammar Decl* where {
    Decl := :declaration(grammar.nonterminal)
          | :declaration(grammar.terminal)
}
```

The expression after `grammar` is the entry rule. Juxtaposition is sequence, `|` is alternatives, parentheses group, and `?`, `*`, and `+` express optionality and repetition. Quoted strings match literal text. `:keyword` forms identify Bloom-specific grammar constructs. This grammar accepts repeated terminal or nonterminal declarations; a Bloom declaration list is explicitly written `:declarations(context)` instead.

Kind paths describe the hierarchy of child kinds. They are vocabulary references, not source-file declaration addresses. `grammar.nonterminal` identifies the nonterminal kind beneath the grammar kind. The exact qualification from a flora's exported roots is specified with the component vocabulary, without introducing special modules.

## Developing child kinds across passages

The grammar kind can be specified using the same vocabulary:

```text
declaration-kind grammar {
    grammar Decl* where {
        Decl := :declaration(grammar.nonterminal)
              | :declaration(grammar.terminal)
    }

    buds {
        …grammar-buds…
    }
}
```

A later passage contributes a child-kind definition:

```text
:::{bloom} core.declaration-kind :in grammar-buds
declaration-kind nonterminal {
    req rule-name {
        ''Each nonterminal has a name and a grammar expression.''
    }
}
:::
```

The `buds` list describes the child kinds that grammar instances expose. Individual terminal and nonterminal declarations are the buds of an instantiated grammar. Intent can describe behavior before a more precise declaration vocabulary is useful. These snippets illustrate the self-specification structure; the complete grammar also needs the entry-expression and `where` syntax shown above.

## Markdown in a grammar

```text
grammar :markdown*
```

Each unit is a single line or a block. For example, a description grammar can use `"description" :markdown`:

```text
description {{{
    Some **Markdown**.

        An indented example containing }.
}}}
```

The opener must finish its line and its closer stands alone at the opener's indentation. No brace balancing is performed inside the Markdown. The larger delimiter is useful when the content includes braces. An enclosing Bloom directive still bounds the input supplied to the kind grammar.

The grammar vocabulary must also describe Tree-sitter features beyond EBNF: fields, precedence and associativity, lexical controls, conflicts, and external-token declarations. Their concrete author-facing spellings and external-scanner integration remain design questions. Those mechanisms operate within the input extent established by Bloom's outer parser.

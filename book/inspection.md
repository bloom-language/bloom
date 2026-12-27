# Exploring a workspace

Run `bloom serve` in a [Bloom project](configuration-and-build.md) to open the workspace’s **Meta** view. Browse the loaded flora even in an empty project. Or start with a declaration, see how Bloom parsed it, and follow its kind to discover what else the loaded flora let you write. An agent can explore the same information programmatically.

> **`A-workspace-exploration`**: **Authors can find the workspace’s top-level declarations**
> Property: `bloom serve` lists each authored root once, including anonymous roots. Each entry shows its name when present, qualified kind, and source location. Search and filters operate on these roots. Buds have no separate entries.
> Authority: `R-workspace-inspection`
> - Criterion `roots` [test]: Start `bloom serve` on a workspace with a function containing a flowchart and two anonymous top-level flowcharts. Check for exactly three entries with the expected names, qualified kinds and distinct source locations. Open both anonymous entries and check that each selects its own occurrence.
> - Criterion `selection` [test]: Put same-named declarations in different files and declarations of different kinds in one file. Search by name and filter by flora, kind and file, separately and together. Check the exact matching roots, including an empty intersection. Clear the filters and search to recover the full list.

> **`A-declaration-inspection`**: **The selected parse maps back to the declaration in its original file**
> Property: Opening a root shows its source in context and the selected parse tree, including embedded declarations. Selecting a tree node highlights its original source. Inspection requires neither verification nor a presentation from the flora.
> Authority: `R-workspace-inspection`
> - Criterion `source` [test]: Open a declaration surrounded by Markdown prose with multibyte characters before it. Check the file path, surrounding text and highlighted declaration against the original file. Repeat with a declaration in Rust comments and check the mapping across stripped comment prefixes.
> - Criterion `tree` [test]: Open a function containing a flowchart. Check node kinds, field names, child order and source ranges against the example. Select the function name and an embedded chart node in turn and check the exact text highlighted for each.
> - Criterion `independent` [test]: Inspect a declaration whose assessment and rendering operations would fail if called. Check that the source and tree are available and neither operation ran.

> **`A-vocabulary-exploration`**: **Authors can follow declarations, kinds and contexts across flora**
> Property: The workspace groups vocabulary by loaded flora independently of source discovery and parsing. Each kind and context has its own page. Links retain the defining flora and complete kind or context name. A kind can support a context, use it in its grammar, or do both.
> Authority: `R-workspace-inspection`
> - Criterion `catalog` [test]: Start `bloom serve` with source discovery and parsing disabled. Compare the listed flora, kinds and contexts with the components’ exports. Open every kind and context from the catalog, including same-named entries from different flora, and check the owner and qualified name.
> - Criterion `grammar` [test]: Inspect an exported grammar containing named rules, nested sequences and alternatives, literals and a context reference. Check the displayed rule names, grouping, order and reference target against the export. Change a rule in the component and check that reloading its vocabulary changes the displayed rule.
> - Criterion `kinds` [test]: Load two flora exporting the same local kind name with different grammars. Enumerate their kinds, then follow each declaration’s kind link. Check that the destination shows the correct owner, grammar and supported contexts. Follow its instances link and check that only roots of that qualified kind appear.
> - Criterion `contexts` [test]: Load two same-named contexts from different flora. Follow links from a grammar reference and a supporting kind to the shared context they name. Check its owner, options and required flags, and follow links back to the exact sets of supporting kinds and referencing grammars. Exclude kinds referring only to the other context.

> **`A-inspection-parity`**: **Agents can retrieve the same workspace information as Meta users**
> Property: Every fact and navigable relationship shown in Meta is available through a structured programmatic interface for the same workspace state.
> Authority: `R-inspection-parity`
> - Criterion `declarations` [test]: For one loaded workspace compare the browser’s full and filtered root lists with programmatic results. Open the same occurrence through both interfaces and compare its name, qualified kind, original source, parse nodes, fields and ranges, including an embedded declaration.
> - Criterion `vocabulary` [test]: Without any source files, compare the loaded flora and their vocabulary through both interfaces. Follow kind, context and reverse links and compare qualified destinations, grammars, supported contexts and options.
> - Criterion `instances` [test]: Follow declaration-to-kind and kind-to-instances links through both interfaces. Compare qualified destinations and instance sets, including an unused kind.

## Browse a grammar before writing any source

Open Rust in the workspace and choose `rust.function`. Meta displays the grammar returned by the component as named rules. The **Rules** view uses `|` for alternatives, parentheses for grouping, `ε` for an empty match and `*` for repetition. Follow a rule name to highlight its definition. Switch to **Raw JSON** to compare the rule with the component’s grammar data. Follow the body’s `#core.code` reference to see which loaded kinds can appear there. This path works even when the workspace contains no functions.

## Why can a flowchart appear inside a function?

Search for [`load_configuration`](program.md#flowcharts) and open the function. Expand its body in the tree to find the anonymous flowchart. Select a chart node to locate it in the file.

Follow the function’s `rust.function` link. Its [grammar](flora.md) uses `#core.code` for the body. Follow that reference to the context page. Rust’s function grammar appears among the grammars that **use** the context. Mermaid’s flowchart appears among the kinds that **support** it. This is how the function admits a diagram without naming Mermaid in its grammar.

Open the flowchart kind and follow its instances link. The workspace now lists standalone flowcharts. If every chart occurs inside a function, the list is empty even though the kind is loaded and its syntax appears in the function’s tree.

# Exploring a workspace

Run `bloom serve` in a [Bloom project](configuration-and-build.md) to open the workspace’s **Meta** view. Browse the loaded flora even in an empty project. Or start with a declaration, see how Bloom parsed it, and follow its kind to discover what else the loaded flora let you write. An agent can explore the same information programmatically.

## Browse the project by source

Meta starts with the workspace root `/` selected unless the project specifies a start page. Selecting any directory leaves the main area empty. The left column offers three ways into the same workspace. The middle shows the selected content. When a file is open, its outline stays on the right.

| **Workspace** · Declarations · Project | Contents · `spec/storage.rs` | Outline |
|---|---|---|
| ▾ spec | `15   pub fn load(path: String) -> Self {` | `struct[Config]` |
|    guide.md | `16       Self { path }` | `impl[Config]` |
|    **storage.rs** | `17   }` | ↳ **`fn[load]`** |

**Workspace** lists files and folders. **Declarations** offers search and filters across authored roots. **Project** starts with the loaded flora and leads to their kinds, contexts and outline providers.

For example, follow the [target property](#follow-a-property-into-source) to `Config::load`. The middle column opens the whole file at the method, with the original line numbers. Select `struct[Config]` on the right to move to the type definition without losing the file. Switch the left column to **Declarations** to find another root while keeping your place in the source.

> **`A-source-browser`**: **Meta opens the workspace at a source location**
> Property: The left column switches between Workspace, Declarations and Project. A file selection opens its contents alongside its outline. An optional [start page](configuration-and-build.md#choosing-a-start-page) selects the initial directory, file or outline item when opening Meta without an explicit destination.
> Authority: `R-workspace-inspection`; `R-inspection-parity`
> - Criterion `navigation` [test]: Open a file from Workspace. Select a nested method in its outline. Check the original line numbers and selected range. Switch the left column twice and check that the source selection remains until another destination is opened.
> - Criterion `unavailable` [test]: Configure a missing or ambiguous item. Report the failed address and keep the workspace browsable. Open a file with no outline and inspect its entire source. Check that the same information is available programmatically.
> - Criterion `entry-points` [test]: Reach the same method through its file outline and through a declaration property. Compare both selections with the programmatic outline address and range. Open Project and follow a flora to its providers.
> - Criterion `start-page` [test]: Open Meta with a directory, a file root, a nested method and no configured start page. Check that the selected directory leaves the main area empty and the default selects `/`. Check the initial selection in each case. Open a direct link to another item and check that it takes precedence.

> **`A-example-parsing`**: **The explorer shows the interpretation supplied by the loaded flora**
> Property: The playground and workspace dispatch to the same Wasm parsers. Bloom fixes paragraph boundaries before trying candidates. One complete reading wins over any partial readings. Multiple complete readings yield an ambiguity. Without a complete reading, retain a sole partial reading. Zero or several partial readings yield a host error declaration, retaining competing partial readings for inspection.
> Authority: `D-flora-parsing`; `D-flora-grammar-format`; `R-inspection-parity`
> - Criterion `optional-grammar` [test]: Inspect and parse a kind with no documented grammar. Display a documented grammar for another kind without using it to recognize input.
> - Criterion `grammar-origin` [test]: Rebuild only the guest parser with a different keyword. Check that the old keyword fails while the displayed grammar stays unchanged.
> - Criterion `independent` [test]: Give two candidates the same paragraph. Check ambiguity, then select either kind explicitly. Remove all applicable kinds and check the unrecognized paragraph.
> - Criterion `recovery` [test]: Try one complete and one partial reading, two partial readings, and one partial reading alone. Check which identities and diagnostics remain visible in each case.
> - Criterion `fidelity` [test]: Compare shallow diagnostics, properties and token captures from each component with the API and Meta. Select a nested token after multibyte text and CRLF line breaks.

> **`A-example-construction`**: **The declaration explorer follows host-wrapped instances**
> Property: Bloom wraps each returned declaration in a host handle. Clones reference the same declaration. Separate parses of identical anonymous input remain distinct. The flora can retain its chosen embedded handles for syntax and choose logical buds independently. Bloom follows syntax for highlighting and nested diagnostics. Each declaration reports only its own diagnostics and decides its own partiality. Losing parses remain provisional and have no published buds.
> Authority: `R-cross-flora-contexts`; `R-workspace-inspection`; `R-inspection-parity`
> - Criterion `property-references` [test]: Open a Rust function in Properties by default. Follow a declaration in its body and compare its identity with the corresponding syntax element and bud. A reference alone adds neither syntax nor a bud. Reject a reference imitated in plain JSON.
> - Criterion `selected-input` [test]: Compare the names, properties and contents for two different inputs. Check that syntax includes a quoted intent omitted from the logical buds.
> - Criterion `dispatch` [test]: Change a chart’s guest serialization. Observe the change through its enclosing Rust declaration and through inspection of the same handle.
> - Criterion `expansion` [test]: Generate two same-named functions. Check distinct identities with the same parent. Remove the target flora and inspect generated errors in their original positions.
> - Criterion `parse-origin` [test]: Reject invalid UTF-8 boundaries and ranges outside the input. Move two identical children past multibyte text and check distinct enclosing ranges and identical local spans.
> - Criterion `bud-identity` [test]: Enumerate an eager and a lazy parent twice. Check when each child was first constructed and that subsequent calls retain the same declarations in the same order.
> - Criterion `provenance` [test]: Reject an unrelated source as an embedding. Follow a chart within a generated function to the same generated origin. Selecting generated text leaves authored text intact.
> - Criterion `bud-order` [test]: Reverse the handles returned by a guest while keeping syntax order fixed. Selecting the first bud must lead to the second source occurrence.
> - Criterion `failures` [test]: Embed an unknown paragraph, a partial chart and a valid chart. Inspect all three in order. Verify that the function can remain complete and its shallow diagnostics stay empty.

> **`A-workspace-exploration`**: **Authors can find the workspace’s top-level declarations**
> Property: `bloom serve` lists each authored root once, including anonymous roots. Each entry shows its name when present, qualified kind, and source location. Search and filters operate on these roots. Buds have no separate entries.
> Authority: `R-workspace-inspection`
> - Criterion `roots` [test]: Start `bloom serve` on a workspace with a function containing a flowchart and two anonymous top-level flowcharts. Check for exactly three entries with the expected names, qualified kinds and distinct source locations. Open both anonymous entries and check that each selects its own occurrence.
> - Criterion `selection` [test]: Put same-named declarations in different files and declarations of different kinds in one file. Search by name and filter by flora, kind and file, separately and together. Check the exact matching roots, including an empty intersection. Clear the filters and search to recover the full list.

> **`A-declaration-inspection`**: **The selected parse maps back to the declaration in its original file**
> Property: Opening a root shows its source in context and the selected parse tree, including embedded declarations. Selecting a tree node highlights its original source. Inspection requires neither verification nor a presentation from the flora.
> Authority: `R-workspace-inspection`
> - Criterion `source` [test]: Open a declaration surrounded by Markdown prose with multibyte characters before it. Check the file path, surrounding text and highlighted declaration against the original file. Repeat with a declaration in Rust comments and check the mapping across stripped comment prefixes.
> - Criterion `tree` [test]: Open a function containing a flowchart. Check capture names, embedded identities, child order and source ranges against the example. Select the function name and an embedded chart node in turn and check the exact text highlighted for each.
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
> - Criterion `declarations` [test]: For one loaded workspace compare the browser’s full and filtered root lists with programmatic results. Open the same occurrence through both interfaces and compare its name, qualified kind, original source, syntax elements, properties and ranges, including an embedded declaration.
> - Criterion `vocabulary` [test]: Without any source files, compare the loaded flora and their vocabulary through both interfaces. Follow kind, context and reverse links and compare qualified destinations, grammars, supported contexts and options.
> - Criterion `instances` [test]: Follow declaration-to-kind and kind-to-instances links through both interfaces. Compare qualified destinations and instance sets, including an unused kind.

> **`A-inspection-sdk`**: **Rust clients and Bloom share the inspection model**
> Property: Bloom constructs the public `bloom-cli-sdk` types for CLI and Meta responses. Rust clients deserialize those same types with Serde. Flora-defined fields retain presentation order in maps of recursive property values. Declaration and outline references are distinct variants.
> Authority: `R-inspection-parity`
> - Criterion `properties` [test]: Deserialize a function from CLI output. Check field order and typed parameters. Follow references in its body to the same records as embedded syntax and logical buds.
> - Criterion `outlines` [test]: Deserialize a workspace. Follow an outline property and resolve its selector independently. Compare the selected source range and check that an ambiguous selector reports a resolution error.

## Inspect project sources

Run `bloom inspect` for JSON or open `bloom serve` and select **Declarations**. The browser reads the same snapshot at `/api/workspace`. Each root gives its file, one-based line, half-open UTF-8 byte range, and the index and count of its entries in the declaration list. The first entry is the root, followed by its buds in traversal order. Tree rows are local to the root. Follow its kind and select **View instances** to return to a filtered root list.

In the sample workspace, open `spec/guide.md` and select **Loading configuration**. Under **Declarations**, follow **settings · line 12**. The editor opens at the requirement inside the Markdown directive. **In Loading configuration** takes you back to its section. In `bloom inspect`, use the root’s `owner` as an index into that file’s outline items. A standalone declaration has no outline owner.

In `spec/storage.rs`, select `fn[load]` and open **explicit_path · line 10**. In **Syntax**, select the intent’s string token. Meta selects the text inside the comment, preserving the original file and line numbers. In Rust, `root.source(&snapshot.files[&root.file])?` recovers the parser input from `root.source_ranges`. The enclosing `start..end` spans the physical source, including intervening comment markers.

## Inspect the constructed declarations

**Properties** opens first. In the [function example](#try-an-example), inspect the function’s name, visibility, parameters and return type. Follow the flowchart in **Body** to see its edges. **Back** returns to the function. Each flora chooses its fields. A field can contain ordinary data, lists, named fields and references to other declarations at any depth.

**Buds** lists the [logical children](component.md#constructing-declarations) in the order the flora returns them. Select a bud to open its properties. Expand **Declaration details** for its parent, context and serialized contents.

**Syntax** shows tokens, diagnostics, embedded declarations and alternative readings. Choose **Show in syntax** from the chart’s properties to select its original text. A quoted intent appears in the function body and syntax even though the Rust flora omits it from buds. A property reference alone adds no syntax, diagnostics or buds. Two identical charts have distinct identities within the snapshot. Identities can change after an edit.

With the [demo flora](working-on-bloom.md#try-the-demo-flora) loaded, open `demo.functions` and enter `functions load, save, reset`. In **Buds**, select `save` and expand **Generated source and syntax**. Select the identifier to highlight it in `fn save() {}`. The original editor still contains the shorthand.

## Follow a property into source

In `examples/workspace`, open the declaration in `spec/implementation.bloom` and follow **target** in **Properties**. The demo flora writes the reference as follows.

```bloom
outline spec/storage.rs impl[Config] fn[load]
```

The property carries a workspace-relative path and two selector steps. Bloom finds the `Config` implementation, then its `load` method. The middle column highlights the method in the complete file. The outline column shows the selector and hashes. Open `spec/guide.md` in **Workspace** to see `markdown.file` delegate a Rust fence to `rust.file`. Select **Loading configuration** to highlight the section, then **Name** to isolate the heading text. Select **example** inside the fence to highlight the function in the same file.

In **Source ranges**, select **Name**, **comment** and **annotation** in turn. The highlights move from `load` to its documentation and then to `#[must_use]`. The same controls locate diagnostics in a recovered outline. **Hashes and source range** shows the exact source hash, selector identity and any structural fingerprints supplied by the provider. The snapshot reports these ranges as half-open UTF-8 byte offsets from the start of the file, including for embedded items.

A path alone selects the file. Use `fn[run]#2` for the second of two matching siblings or `field[#HASH]` with the displayed identity hash for an unnamed field. Missing or ambiguous targets leave an explanation beside the property. Inspect the same result in `bloom inspect` under `outlines` and the property's `$outline` field. The numeric target indexes the file's items only within that snapshot.

## Browse a grammar before writing any source

Open Rust in the workspace and choose `rust.function`. Meta displays the grammar returned by the component as named rules. The **Rules** view uses `|` for alternatives, parentheses for grouping, `ε` for an empty match and `*` for repetition. Follow a rule name to highlight its definition. Switch to **Raw JSON** to compare the rule with the component’s grammar data. Follow the body’s `#core.code` reference to see which loaded kinds can appear there. This path works even when the workspace contains no functions.

## Try an example

On a kind page, edit the example to ask the loaded component to parse it. For `rust.function`, try this input.

```text
fn load() {
    flowchart { start --> done }
}
```

Select `mermaid.flowchart` in the tree to highlight the nested declaration. Delete the final brace to see a partial function with a diagnostic at the missing brace. Fix the example to get a fresh tree or choose **Reset** to restore the sample. Editing here leaves workspace files untouched.

## Why can a flowchart appear inside a function?

Search for [`load_configuration`](program.md#flowcharts) and open the function. Expand its body in the tree to find the anonymous flowchart. Select a chart node to locate it in the file.

Follow the function’s `rust.function` link. Its [grammar](flora.md) uses `#core.code` for the body. Follow that reference to the context page. Rust’s function grammar appears among the grammars that **use** the context. Mermaid’s flowchart appears among the kinds that **support** it. This is how the function admits a diagram without naming Mermaid in its grammar.

Open the flowchart kind and follow its instances link. The workspace now lists standalone flowcharts. If every chart occurs inside a function, the list is empty even though the kind is loaded and its syntax appears in the function’s tree.

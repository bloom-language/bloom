# Working on Bloom

Start with [What is a Bloom program?](program.md) for the core design and [Specifying Rust declarations](character.md) for the worked example. The project phase and section roles live in `anchorbook.toml`. The Markdown files under `book/` are the editable sources. The root `book.toml` configures mdBook.

## Try a project

Use a trusted project. Preparing flora runs Cargo, including build scripts, and compiles native parsers. Install the Wasm target and a C compiler. From the repository root:

```sh
rustup target add wasm32-wasip2
cargo build --locked
cd examples/workspace
../../target/debug/bloom inspect
../../target/debug/bloom serve
```

The example selects local Rust, Mermaid and Demo packages alongside implicit core. Filter for `load`, open it, and select its flowchart. The anonymous chart at the end of `spec/storage.bloom` has an explicit Mermaid selector. Remove the fences and rerun `inspect` to see the ambiguity with Demo. Restart the server after edits.

`build`, `inspect`, `parse` and `serve` prepare flora from the nearest enclosing `Bloom.toml`. Core builds from this checkout. `inspect` prints the snapshot and returns a failing status when there are diagnostics. Review the [configuration syntax](configuration-and-build.md) and [implementation scope](roadmap.md#bloom-sources). The sample uses local paths and requires no published flora. Registry versions use Cargo and a project-local `Bloom.lock`.

## Run the vocabulary browser

From the repository root, build the three sample components and optional demo and start the host.

```sh
rustup target add wasm32-wasip2
cargo build --locked --target wasm32-wasip2 -p bloom-core -p bloom-rust -p bloom-mermaid -p bloom-demo
cargo run --locked -- serve
```

Open the printed loopback URL. Follow `rust.function`, then `#core.code` in the body rule, then `mermaid.flowchart`. Switch between **Rules** and **Raw JSON**. The browser reads the entire catalog from `/api/vocabulary`. Use `--port 0` for an available port or pass paths to prebuilt components after `serve` to replace the default set. Restart the host after rebuilding a component.

The example editor needs a C compiler on the host. On first use of a kind, Bloom generates a native Tree-sitter parser from the loaded grammar in a temporary directory and caches it for the server session. Use trusted local components. To try the same operation programmatically, send up to 32 KiB of example text.

```sh
curl --json '{"kind":"rust.function","source":"fn load() {\n  flowchart { a --> b }\n}"}' http://127.0.0.1:3000/api/parse
```

The response contains `valid` and a preorder list of nodes with depth, kind, field, named status, half-open UTF-8 byte ranges and error and missing flags. The flattened `nodes` use editor coordinates. In `parses`, each independent parse records its root row, grammar and range relative to `parent_row` or the root input. `diagnostics` reports unmatched or ambiguous paragraphs and candidate names. A recovered tree with syntax errors has `valid: false`.

A valid example also returns `declarations` in the order obtained by following buds. Each entry gives its request-local identity, kind, optional name, parent, context, contents, bud identities and any address component and context options. For authored declarations, `node` indexes the submitted tree from zero. For generated declarations, `node` is null and `generated` contains the generated source and nodes with local byte ranges. A constructor failure sets `construction_error` and leaves `declarations` empty. The playground limits construction to 16 levels, 64 instances and 64 generated parse requests per example, each with up to 32 KiB of input.

Rebuild the components after changes to `wit/discovery.wit`. This prototype world extends [vocabulary discovery](roadmap.md#bloom-browse-flora) with host grammar and parse-tree resources, a borrowed directory and construction context, and separate host and guest declaration resources. Without a manifest, or with explicit component paths or `--demo`, the playground loads prebuilt artifacts directly. The sample grammars illustrate a subset of the languages. The [full WIT draft](component.md#wit-draft) describes later operations.

### Try the demo flora

Run the following command from the repository root after building all four components.

```sh
cargo run --locked -- serve --demo
```

Open `demo.functions` and enter `functions load, save with charts`. Inspect the generated functions and their embedded charts in **Declarations**. Open `rust.function` and change `done` to `finish` in the default sample. Both `demo.chart` and `mermaid.flowchart` now match. Select the diagnostic to highlight the paragraph. Restrict it to Mermaid by replacing the paragraph with the following section.

```text
    :::{bloom} mermaid.flowchart
    flowchart { start --> finish }
    :::
```

### Review progress through integration tests

Use Rust integration tests as the primary way to review implementation progress. At the start of each milestone, draft integration tests for review before implementing the behavior. Show what an author writes, the command they run, and the result they should see. Revisit those same tests when assessing the milestone. When reporting progress, link the relevant tests, show the key inputs and assertions, and say what passed and what remains untested. Supplement these examples with focused checks for properties the CLI cannot demonstrate, such as parser provenance or browser navigation.

Use `.expect_declarations(...)` to show the declaration hierarchy in bud order. The helper checks identities and parent links and shows leaf contents with a `|` prefix. Use `.expect_parses(...)` to show each grammar and its half-open byte range relative to the enclosing parse or root input. Keep direct `.json()?` assertions for details those views omit, such as generated source identities and diagnostic candidates.

### Test a single example

Run `cargo run --locked -- parse rust.function src/lib.rs` with a file containing one example of the selected kind. The command accepts the same component paths or `--demo` as `serve`. It prints the same JSON as `/api/parse`. Invalid parses and construction failures produce JSON and a failing exit status. Command errors go to stderr.

The Rust integration tests in `tests/examples.rs` need the Wasm target and a C compiler. Run all of them or select one by name.

```sh
cargo nextest run --locked -p bloom --test examples
cargo nextest run --locked -p bloom resolve_ambiguity_by_editing_the_file
```

Each `BloomFixture` writes its files under a fresh temporary directory. Multiline strings lose common indentation. Use `.flora(["rust", "mermaid"])` to generate a manifest pointing at local packages in this checkout. An explicit fixture manifest takes precedence. Only the build invokes Cargo. Bloom runs in the test process with an explicit working directory and captured output.

Use `.run(args)` for a single invocation. Use `.build()?` to keep the directory, then alternate `workspace.write(path, text)?` and `workspace.run(args)?`. Each invocation loads a fresh engine. These tests exercise edits on disk without testing incremental reuse. Review inline snapshots after updating a selected test with `UPDATE_EXPECT=1`.

### Check the prototype

Build the components as above. The browser test requires Node.js and Playwright with Chromium. It starts temporary servers and builds modified Rust and Mermaid components in a temporary workspace using the cached Cargo dependencies.

```sh
cargo build --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo nextest run --workspace --locked
npm install --prefix target/browser-tests playwright@1.66.1
target/browser-tests/node_modules/.bin/playwright install chromium
NODE_PATH="$PWD/target/browser-tests/node_modules" node tests/explore.cjs
```

## Keeping design documents

The Design documents section of the book preserves the reasoning behind Bloom’s requirements, decisions, and anchors. When picking up a design topic, read its document alongside the records it lists. For example, the [Character discussion](design-documents/character.md) explains how the placement of one intent changes the work we ask a model to do.

As a discussion develops, update its document or add a chapter to that section. Preserve the motivating question, concrete examples and expected outcomes, alternatives considered, reasons for the choices, and questions still open. Include enough detail for someone who missed the discussion to follow the reasoning. Link to worked examples when their full text already lives in the book.

End each document with **Resulting records**, listing the requirements, decisions, and anchors by identifier with links to their definitions. Say when a category has no records yet. When a choice changes, update the governing records and the document together, explaining which example or constraint led to the change. An exploratory idea can stay in the notes until the project adopts it.

## Checking the book

From the repository root, install the Book tools and run the checks:

```sh
cargo install anchor-book --version '=0.1.1' --locked
cargo install mdbook --version '=0.5.4' --locked
cargo install mdbook-mermaid --version '=0.17.1' --locked
mdbook-mermaid install .
anchorbook check --config anchorbook.toml
mdbook build
```

Open `target/anchorbook/index.html` to read the rendered book. The structural check and render exercise the Book. Design chapters and tutorials describe the goal system in the present tense. The roadmap records what is implemented, remaining work, and verification evidence; a successful Book build does not establish that the described Bloom behavior is implemented.

## Publishing the book

The `Publish book` GitHub Actions workflow installs the same pinned tools, checks
the Book structure, and builds it on pull requests and pushes to `main`. Successful
builds on `main` publish `target/anchorbook` to
[GitHub Pages](https://nikomatsakis.github.io/bloom/). The workflow can also be run
manually on `main` from the Actions tab.

In the repository's Settings → Pages, the publishing source must be **GitHub
Actions**. Keep the tool versions in `.github/workflows/book.yml` and the local
installation commands above in sync.

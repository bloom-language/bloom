# Working on Bloom

Start with [What is a Bloom program?](program.md) for the core design and [Specifying Rust declarations](character.md) for the worked example. The project phase and section roles live in `anchorbook.toml`. The Markdown files under `book/` are the editable sources. The root `book.toml` configures mdBook.

## Try a project

Use a trusted project. Preparing flora runs Cargo, including build scripts. The Rust outline provider compiles Tree-sitter and its C grammar into the guest.

`cargo xtask setup` prepares the Rust target `wasm32-wasip2` and the WASI SDK. A native build of the Bloom host runs the same setup automatically. Run the task explicitly before building Wasm components directly from a fresh checkout. Cargo builds the C dependencies before it runs a flora's build script.

The first setup uses `rustup` for a missing Rust target, and `curl` and `tar` for [WASI SDK 35](https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-35). It verifies the archive's SHA-256 digest before unpacking it. The SDK lives under `.bloom-tools/wasi-sdk-35.0` in the checkout and survives `cargo clean`. To supply an existing SDK, export `WASI_SDK_PATH` pointing to its root before running Cargo.

Set `CARGO_NET_OFFLINE=true` to require existing tools and cached dependencies. To build just the native host without preparing the guest toolchain, use `BLOOM_SKIP_SETUP=1 cargo build --locked`. The host can serve prebuilt components without the SDK.

From the repository root:

```sh
cargo build --locked
cd examples/workspace
../../target/debug/bloom inspect
../../target/debug/bloom serve
```

The example selects local Rust, Markdown, Mermaid and Demo packages alongside implicit core. Open `spec/guide.md` in **Workspace** and select the heading, then the Rust function inside its code fence. Return to the heading and open the `settings` requirement under **Declarations**. The configured start page selects `Config::load` in `spec/storage.rs`. Follow **explicit_path** under **Declarations** to inspect the requirement in its Rust doc comment. Switch the sidebar to **Declarations**, filter for `load`, open the declaration and select its flowchart. The anonymous chart at the end of `spec/storage.bloom` has an explicit Mermaid selector. Remove the fences and rerun `inspect` to see the ambiguity with Demo. Restart the server after edits.

`build`, `inspect`, `parse` and `serve` prepare flora from the nearest enclosing `Bloom.toml`. Core builds from this checkout. `inspect` prints the snapshot and returns a failing status for invalid declarations. Outline diagnostics stay with their items and are available even if a file contains no declarations. Review the [configuration syntax](configuration-and-build.md) and [implementation scope](roadmap.md#bloom-sources). The sample uses local paths and requires no published flora. Registry versions use Cargo and a project-local `Bloom.lock`.

## Run the vocabulary browser

From the repository root, build the three sample components and optional demo and start the host.

```sh
cargo xtask setup
cargo build --locked --target wasm32-wasip2 -p bloom-core -p bloom-rust -p bloom-mermaid -p bloom-demo
cargo run --locked -- serve
```

Open the printed loopback URL. Follow `rust.function`, then `#core.code` in the body rule, then `mermaid.flowchart`. Switch between **Rules** and **Raw JSON**. The browser reads the entire catalog from `/api/vocabulary`. Use `--port 0` for an available port or pass paths to prebuilt components after `serve` to replace the default set. Restart the host after rebuilding a component.

The editor invokes the selected Wasm kind. Flora can parse source without supplying a grammar. Try the same operation programmatically with up to 32 KiB of input.

```sh
curl --json '{"kind":"rust.function","source":"fn load() {\n  flowchart { a --> b }\n}"}' http://127.0.0.1:3000/api/parse
```

The response contains `valid`, aggregate `diagnostics`, logical `declarations` in bud order and `records` for the whole inspection, including embedded syntax and unresolved alternatives. Follow `syntax[].embedded`, `buds` and `alternatives` by identity. Each record has shallow diagnostics and token captures in local half-open UTF-8 bytes. Its own start and end refer to the root input or its generated origin. In `properties`, a value such as `{"$declaration": 2}` refers to the record with identity 2 in this snapshot. Only Bloom can emit that reserved key from a declaration handle. A property can refer to a record absent from both syntax and buds. Error declarations preserve positions in the sequence. A partial declaration remains inspectable.

Rebuild all components after changes to `wit/discovery.wit`. This is the active snapshot interface. The [full WIT draft](component.md#wit-draft) also describes future verification and presentation. The sample parsers cover a subset of their languages. The prototype guards against runaway recursion at 16 nested parser calls. Siblings, generated sources and speculative attempts share no fixed count budget. Each live candidate retains a Wasm instance, so large expansions can consume substantial memory.

### Try the demo flora

Run the following command from the repository root after building all four components.

```sh
cargo run --locked -- serve --demo
```

For workspace navigation, run `../../target/debug/bloom serve` from `examples/workspace`. Open `demo.outline` and enter `outline spec/storage.rs impl[Config] fn[load]`. The demo resolves the method through the host. **Properties** shows its name, kind and content hash, with links to the method and its enclosing implementation. Remove `fn[load]` to inspect the implementation and follow its children. The standalone `--demo` session has no workspace files to resolve.

Open `demo.bundle` and enter `bundle load`. In **Properties**, follow the `demo.item` in Members to see its preview role. In **Buds**, select the item named `load` to see its summary role. In **Syntax**, select the identifier inside the embedded item. These three local items are distinct. The wrapped group in Members is also the second bud. First and Again point to the same generated Rust function under that group.

Open `demo.functions` and enter `functions load, save with charts`. Inspect the generated functions and their embedded charts in **Buds**. Open `rust.function` and change `done` to `finish` in the default sample. Both `demo.chart` and `mermaid.flowchart` now match. Open **Syntax** and select the diagnostic to highlight the paragraph. Restrict it to Mermaid by replacing the paragraph with the following section.

```text
    :::{bloom} mermaid.flowchart
    flowchart { start --> finish }
    :::
```

### Review progress through integration tests

Use Rust integration tests as the primary way to review implementation progress. At the start of each milestone, draft integration tests for review before implementing the behavior. Show what an author writes, the command they run, and the result they should see. Revisit those same tests when assessing the milestone. When reporting progress, link the relevant tests, show the key inputs and assertions, and say what passed and what remains untested. Supplement these examples with focused checks for properties the CLI cannot demonstrate, such as parser provenance or browser navigation.

Use `.expect_declarations(...)` to show the declaration hierarchy in bud order. The helper checks identities and parent links and shows leaf contents with a `|` prefix. Use `.expect_parses(...)` to show each syntax declaration and its half-open byte range within its origin. Use `.workspace()?` for `bloom inspect` and `.parse()?` for `bloom parse` to check details such as generated source identities and diagnostic candidates. Both helpers deserialize the actual command output into the [shared inspection model](inspection.md#inspect-project-sources).

Use `bloom-cli-sdk` for Rust clients of Bloom. The CLI and Meta construct its `Inspection`, `Parse` and `Catalog` types directly. Keep JSON at the Serde boundary. Use `bloom-flora-sdk` inside a Wasm component to implement a flora.

### Test a single example

Run `cargo run --locked -- parse rust.function src/lib.rs` with a file containing one example of the selected kind. The command accepts the same component paths or `--demo` as `serve`. It prints the same JSON as `/api/parse`. Partial and erroneous parses produce JSON and a failing exit status. Command errors go to stderr.

The Rust integration tests in `tests/examples.rs` need the Wasm target. Run all of them or select one by name.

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

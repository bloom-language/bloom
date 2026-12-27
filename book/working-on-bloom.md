# Working on Bloom

Start with [What is a Bloom program?](program.md) for the core design and [Specifying Rust declarations](character.md) for the worked example. The project phase and section roles live in `anchorbook.toml`. The Markdown files under `book/` are the editable sources. The root `book.toml` configures mdBook.

## Run the vocabulary browser

From the repository root, build the three sample components and start the host.

```sh
rustup target add wasm32-wasip2
cargo build --locked --target wasm32-wasip2 -p bloom-core -p bloom-rust -p bloom-mermaid
cargo run --locked -- serve
```

Open the printed loopback URL. Follow `rust.function`, then `#core.code` in the body rule, then `mermaid.flowchart`. Switch between **Rules** and **Raw JSON**. The browser reads the entire catalog from `/api/vocabulary`. Use `--port 0` for an available port or pass paths to prebuilt components after `serve` to replace the default set. Restart the host after rebuilding a component.

The example editor needs a C compiler on the host. On first use of a kind, Bloom generates a native Tree-sitter parser from the loaded grammar in a temporary directory and caches it for the server session. Use trusted local components. To try the same operation programmatically, send up to 32 KiB of example text.

```sh
curl --json '{"kind":"rust.function","source":"fn load() { flowchart { a --> b } }"}' http://127.0.0.1:3000/api/parse
```

The response contains `valid` and a preorder list of nodes with depth, kind, field, named status, half-open UTF-8 byte ranges and error and missing flags. A recovered tree with syntax errors has `valid: false`.

A valid example also returns `declarations` in the order obtained by following buds. Each entry gives its request-local identity, kind, optional name, parent, context, contents, bud identities and zero-based index into `nodes`. A constructor failure sets `construction_error` and leaves `declarations` empty. The playground limits construction to 16 levels and 64 instances per example.

Rebuild all three components after changes to `wit/discovery.wit`. This prototype world extends [vocabulary discovery](roadmap.md#bloom-browse-flora) with typed snapshots, a borrowed directory and construction context, and separate host and guest declaration resources. The prototype loads local artifacts directly and does not read manifests or source declarations. The sample grammars illustrate a subset of the languages. The [full WIT draft](component.md#wit-draft) describes later operations.

### Check the prototype

Build the components as above. The browser test requires Node.js and Playwright with Chromium. It starts temporary servers and builds modified Rust and Mermaid components in a temporary workspace using the cached Cargo dependencies.

```sh
cargo build --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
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

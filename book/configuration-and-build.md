# Bloom configuration and build

A project author checks in `Bloom.toml` to tell Bloom where to find declarations and which flora to load. Running `bloom build` prepares the flora for use by the [Bloom executable](cli.md). With one `Bloom.toml` at the workspace root, every discovered declaration uses that manifest’s flora. Check in `Bloom.lock` at the workspace root. Everything under `target/bloom/` can be regenerated.

> **`A-project-configuration`**: **Every Bloom project has a `Bloom.toml` manifest**
> Property: The manifest’s `[discovery]` section configures source discovery. A `Bloom.toml` can live in any eligible directory, including one without a `Cargo.toml`. Each `[flora]` key names a flora and must match its component’s exported name. A registry entry defaults to the package `flora-<name>` unless `package` overrides it. The entries accept a registry version requirement, a relative path within the local workspace, or `workspace = true` to inherit the named entry from the outer Cargo workspace’s `[workspace.dependencies]`.
> Authority: `R-project-sources`; `R-flora-build`
> - Criterion `manifest` [test]: Load a project with an empty `Bloom.toml` and check that discovery uses the defaults below. Remove the manifest and check that Bloom reports the missing `Bloom.toml`.
> - Criterion `discovery-schema` [test]: In `[discovery]`, accept a string `src` and an `extensions` table with Boolean `bloom`, `md`, and `rs` entries. Reject an unknown discovery field, an unknown extension, or an incorrectly typed value.
> - Criterion `flora-requirements` [test]: Configure two flora names with distinct version ranges in `[flora]` and check that each generated dependency carries its corresponding requirement. Reject an invalid version requirement.
> - Criterion `exported-name` [test]: Resolve `rust = "1.0"` to `flora-rust` and use an explicit package override to select another crate exporting `rust`. Load each under `rust`. Configure a package exporting `rust` as `ferris` and reject the component before linking its vocabulary. Report both names. Apply the same check to a local path.
> - Criterion `workspace-flora` [test]: From a nested manifest without a sibling `Cargo.toml`, select an outer workspace dependency by name with `workspace = true`. Resolve its configured package. Removing that workspace dependency produces an error even if the package remains a workspace member.

> **`A-project-sources`**: **A Bloom project reads standalone declarations and declarations embedded in Markdown or Rust comments**
> Property: Bloom searches recursively under `discovery.src`, relative to `Bloom.toml`. It reads declarations directly from enabled `.bloom` files and from Bloom directives in enabled `.md` files and supported line comments in enabled `.rs` files. All three source forms contribute to the same program. Discovery continues through nested manifests, follows `.gitignore` rules and skips the entire outer workspace `target/` subtree. Bloom reads each discovered source once with the flora selected by its nearest enclosing `Bloom.toml`.
> Authority: `R-project-sources`
> - Criterion `discovery` [test]: Set `src` to `spec`, place distinct declarations in `spec/character.bloom`, `spec/design/inventory.md`, and a comment section in `spec/inventory.rs`, and place a fourth outside `spec/`. Discover exactly the first three. Disable each extension in turn and discover only the other two declarations.
> - Criterion `source-forms` [test]: Put a uniquely recognizable struct declaration in `character.bloom`. In a second project, put the same body in a Bloom directive in `character.md`. In further projects, put the same directive in `//` and `///` comments in `character.rs`. Check that all four yield the same declaration name, kind, and field criteria.
> - Criterion `nested-ownership` [test]: Select distinct flora in root and child manifests whose scans overlap. Discover one child declaration exactly once and resolve its kind with the child manifest. A root-only flora is unavailable there until the child selects it.
> - Criterion `excluded-files` [test]: Put manifests and sources under `target/debug/` and in a Git-ignored directory. Discover none of them. Outside `target/`, check that a file re-included by a `.gitignore` negation in a scanned directory is discovered.

> **`A-local-flora-paths`**: **Local flora paths must resolve to eligible Cargo packages inside the outer workspace root**
> Property: A direct path is relative to its declaring `Bloom.toml`. An inherited path is relative to the outer workspace manifest. The resolved directory must contain a package `Cargo.toml`, lie within the workspace root, and pass the `target/` and `.gitignore` exclusions.
> Authority: `R-flora-build`
> - Criterion `path-base` [test]: Select the same local package by a sibling path from a nested manifest and by a root-relative workspace dependency inherited by another manifest. Both resolve to the authored package.
> - Criterion `invalid-path` [test]: Check for a static error before building for each of an absolute path, an escape from the workspace, a Git-ignored package, a package under `target/`, and a directory missing its package manifest.

> **`A-flora-mirror`**: **Each directory with a Bloom manifest or selected by a flora path has one shadow package**
> Property: For each participating workspace-relative directory `d`, Bloom creates `target/bloom/<d>/Cargo.toml` and an empty `lib.rs`. The shadow takes the effective name and version of the authored package if present. Otherwise Bloom assigns a version and a fresh name such as `__bloom__N` distinct from all authored and generated package names.
> Authority: `R-flora-build`
> - Criterion `generated-workspace` [test]: Include a root manifest, two directories without packages, and a version-inheriting Cargo package selected by path that also has a Bloom manifest. Check member paths, names, versions, empty library targets and uniqueness in the generated workspace. Check that the authored manifests remain unchanged.
> - Criterion `dependency-copy` [test]: Compare `[flora]` with the shadow’s `[dependencies]` for version, path and inherited entries. Relative paths retain their spelling and resolve to the corresponding shadows. Copy inherited entries at the mirror root to preserve their path base.

> **`A-flora-build`**: **Bloom resolves flora before compiling and builds each selected crate in its owning workspace**
> Property: Bloom follows the declaring shadow’s resolved dependency edge to select the exact package. It builds a local flora from its authored manifest in the outer workspace and a registry flora in the mirror. Bloom loads the WebAssembly component Cargo reports for the selected package.
> Authority: `R-flora-build`
> - Criterion `resolution` [test]: Select different registry versions of one flora from two manifests and a local flora from a third. Resolve all three package identities and build locations without invoking a compiler.
> - Criterion `component-per-flora` [test]: Build a local flora with a dependency inherited from its outer workspace and a registry flora with a distinct vocabulary. Check the Cargo invocation for each and load the reported artifacts through the [flora interface](component.md) to confirm both vocabularies.
> - Criterion `independent-build` [test]: Run `cargo build` and `cargo test --workspace` on the host project with a local flora member. Confirm that ordinary native builds and tests can compile that member without triggering a Bloom Wasm build.

> **`A-flora-lock`**: **Bloom keeps `Bloom.lock` synchronized with `target/bloom/Cargo.lock`**
> Property: Bloom seeds Cargo’s dependency resolution from the project’s `Bloom.lock` when present. After a successful build, the two files contain identical bytes, including the mirror’s resolved transitive dependencies. For a local flora the outer `Cargo.lock` governs compilation of the authored crate and its Rust dependencies.
> Authority: `R-flora-build`
> - Criterion `first-build` [test]: Build a registry flora with a transitive dependency in a project with neither lockfile. Compare the files byte for byte and check for both crates’ resolved versions.
> - Criterion `restore` [test]: Delete `target/bloom/`, make a newer compatible dependency available, and rebuild. Check that Cargo uses the versions from `Bloom.lock` and both lockfiles match the original.
> - Criterion `resynchronize` [test]: Change a flora requirement to exclude the locked release and build successfully. Check that both files contain the same new resolution. Then request an unavailable version and verify that the failed build preserves the last successful `Bloom.lock`.

## Configuring a project

The `[discovery]` values below are the defaults. Each extension switch defaults independently to `true`, so `extensions = { md = false, rs = false }` selects standalone Bloom files only. The `[flora]` entries illustrate registry, explicit package and local selections. Core is implicit.

```toml
[discovery]
src = "."
extensions = { bloom = true, md = true, rs = true }

[flora]
rust = "1.0"
mermaid = { package = "my-mermaid-flora", version = "0.5" }
company = { path = "tools/company" }
```

Here `rust` asks Cargo to resolve the crates.io package `flora-rust` with version requirement `1.0`. The component must export `rust`. An explicit package changes which crate Cargo builds while preserving the name used by selectors such as `:::{bloom} mermaid` and references such as `mermaid.flowchart`. Requiring the exported name to match keeps cross-flora references independent of the consuming project.

## Choosing a start page

Set the optional top-level `start-page` in `Bloom.toml` before any table headers. The default is `start-page = "/"`. A directory such as `"/spec/"` selects that folder in Workspace and leaves the main area empty. A file path alone opens the whole file. Append an outline selector after `#` to select an item. A leading slash refers to the workspace root.

Separate steps with `/`. Use `fn[load]#2` for the second matching sibling, `kind@hash` for an anonymous item, and percent escapes for delimiters within a name. For example, `section[Read%2Fwrite]` selects a section named `Read/write`.

```toml
start-page = "spec/storage.rs#impl[Config]/fn[load]"
```

When a visitor opens [Meta](inspection.md#A-source-browser) without a direct link, Bloom selects this method in the file outline and scrolls the source to its definition. A direct link always takes precedence. If the configured target is missing or ambiguous, Meta reports the address in the sidebar and selects the workspace root. Selecting a start page does not expand discovery or grant access to excluded files.

## A nested manifest selects its own flora

Suppose the root manifest selects the Rust flora, and `game/Bloom.toml` selects only the Mermaid flora. A workspace-wide scan reads `game/combat.md` once. Its flowchart uses the Mermaid flora. To also write a Rust declaration in that file, select the Rust flora in `game/Bloom.toml`. If the root `Cargo.toml` already lists the Rust flora in `[workspace.dependencies]`, the child can select it with `workspace = true`.

## Resolving and building the components

`bloom build` creates the mirror at `target/bloom/`. For example, if `game/Bloom.toml` selects `my-flora = { path = "../my-flora" }`, the same entry in `target/bloom/game/Cargo.toml` points to `target/bloom/my-flora/`. Both shadows have empty library targets. The authored implementation stays in `my-flora/`.

Bloom restores the root `Bloom.lock` as `target/bloom/Cargo.lock` if present, then runs `cargo metadata --manifest-path target/bloom/Cargo.toml --format-version 1`. Each selected package ID and its manifest path identify the source for the build. For the example above, the local build uses the authored manifest. For a registry flora, the mirror supplies the manifest and locked resolution.

```sh
cargo build --manifest-path my-flora/Cargo.toml --lib --target wasm32-wasip2 --message-format=json
cargo build --manifest-path target/bloom/Cargo.toml -p "$registry_package_id" --lib --target wasm32-wasip2 --locked --message-format=json
```

Bloom reads the component filename from the selected package’s compiler artifact message. After a successful build it copies the complete mirror lockfile back to the workspace-root `Bloom.lock`. A failed build preserves the last saved `Bloom.lock`.

# Using the Bloom executable

Use `bloom` to [explore a workspace](inspection.md), publish declarations through mdBook, and work with evidence. Each entry point operates on the [Bloom project](configuration-and-build.md).

> **`A-bloom-entry-points`**: **One executable supports checking, presentation, MCP, and evidence authoring**
> Property: `bloom` exposes an mdBook plugin, an MCP server, and commands to check declarations and inspect and author evidence, with a small Rust test adapter that invokes the CLI. Its help gives a high-level introduction, its MCP help provides the agent configuration, and its skill command prints instructions for agents.
> Authority: `R-bloom-entry-points`
> - Criterion `mdbook` [test]: Configure mdBook to run `bloom mdbook` as its plugin. Build a chapter containing a Bloom directive and check that the resulting chapter includes the declaration’s presentation and required page resources, as specified by `A-mdbook-presentation`.
> - Criterion `mcp` [test]: Extract the installation JSON from `bloom mcp --help`, parse it, and launch the configured server command from it. An MCP client can initialize a session with the resulting `bloom mcp` process.
> - Criterion `evidence` [test]: On a project with multiple criteria awaiting evidence, inspect their status, run `bloom evidence author --all`, and inspect status again. Check that authoring covered all eligible criteria and that status agrees with the evidence produced.
> - Criterion `guidance` [test]: Run `bloom --help` and check that a reader can find the entry points below. Run `bloom skill` and check that it gives an agent instructions for inspecting and authoring evidence in a project.

| Command | Intended use |
| --- | --- |
| `bloom --help` | Get high-level instructions and find the command for a task. |
| [`bloom serve`](inspection.md) | Explore the workspace’s declarations, source, parse trees, and vocabulary in Meta or through its programmatic interface. |
| `bloom inspect` | Print the workspace snapshot, including source files, declaration roots, trees, buds and diagnostics, as JSON. |
| `bloom parse KIND FILE` | Parse a single example against a selected kind. |
| `bloom check` | Check the project’s declarations and evidence; fail if obligations are not established. |
| `bloom build` | Build the project’s configured flora as WebAssembly components. |
| `bloom mdbook` | Run Bloom as an mdBook plugin. |
| `bloom mcp` | Start Bloom’s Model Context Protocol server. |
| `bloom mcp --help` | Get the JSON configuration for installing the server in an agent. |
| `bloom evidence status` | Inspect the current state of evidence for the project’s criteria. |
| `bloom evidence author --all` | Author evidence for all eligible criteria in the project. |
| `bloom skill` | Print agent-specific instructions for working with Bloom. |

## Checking a project

> **`A-cli-check`**: **The check command reports obligations and fails when they are not established**
> Property: From a project directory, `bloom check` finds the enclosing `Bloom.toml`, prepares its selected flora using the project build and lockfile rules, discovers the project declarations, and checks all their criteria. It exits zero only for a completed check with every applicable criterion satisfied. Diagnostics identify the affected declaration, criterion, source location where available, and evidence or tool failure. It does not author evidence.
> Authority: `R-bloom-entry-points`; `R-verification-workflow`
> - Criterion `clean-project` [test]: Check a project with `Bloom.toml`, a core requirement, and no generated `target/bloom/`. Discover and assess the requirement without requiring the user to run a separate build command.
> - Criterion `exit-status` [test]: Exercise a satisfied criterion, a demonstrated violation, and insufficient evidence. Report both latter assessments as unsatisfied and show the suggested changes, including what evidence to supply in the insufficient-evidence case. Exercise malformed source and a tool failure and report their causes. Only the completed satisfied case exits zero.
> - Criterion `project-root` [test]: Run from the manifest directory and a subdirectory with no intervening manifest. Check the same project. Run without an enclosing manifest and report the missing project instead of checking an empty program.

`bloom evidence status` lists obligations and the applicability of their recorded evidence and assessments. It distinguishes a current satisfied result from an unassessed candidate or an assessment needing refresh. It is an inspection command, not a substitute for `bloom check`.

`bloom evidence author --all` prepares candidate evidence for all eligible criteria in the selected project. It reports which evidence files it creates or updates and which obligations remain unsupported. The author can review the changes before checking them.

## Checking from a Rust test

Use the [Rust testing integration](integrations/rust-testing.md) to run this same check from `cargo test`. That chapter defines project selection, CLI installation, and failure handling.

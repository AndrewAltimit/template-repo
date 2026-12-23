# Tools

| Directory | Contents |
|-----------|----------|
| [`cli/`](cli/README.md) | Shell scripts that start the AI agent CLIs (Claude, OpenCode, Crush), on the host or in containers |
| [`rust/`](rust/README.md) | Command-line tools and shared libraries for CI, reviews, the project board and the `git`/`gh` guards |
| [`mcp/`](mcp/README.md) | MCP servers, one crate each, and the library they share |

Every Rust crate here is independent: there is no top-level workspace, and each
has its own `Cargo.lock` and `target/`. Rust and Python checks run in
containers:

```bash
automation-cli ci run rust-full     # all Rust checks
automation-cli ci run full          # all Python checks
automation-cli ci list              # single stages
```

Release binaries for Linux x64 are built by
[`automation/ci-cd/build-release-binaries.sh`](../automation/ci-cd/build-release-binaries.sh).
Add a new binary to the list in that script to release it.

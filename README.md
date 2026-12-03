# ailura

Workspace for the `ailura` CLI (`ailura` / `alu` binaries).

## Crates

- `crates/cli` — binary entry points (`ailura`, `alu`).
- `crates/core` — shared CLI core (`ailura_core`).
- `crates/standards` — the `standards` command group.

## Build

```bash
cargo build
cargo test
cargo clippy
cargo fmt --check
```

## Standards CLI

See `crates/standards` for the `standards` subcommand: list/show artifacts, manage versions, and adopt a standard into a repository.
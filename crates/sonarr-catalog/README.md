# sonarr-catalog

Internal operation catalogue crate shared by `sonarr-cli` and `sonarr-mcp`:
every Sonarr operation, declared once.

> **Note:** `sonarr-catalog` is an internal supporting crate for `sonarr-cli`
> and `sonarr-mcp`. Most users looking to call the Sonarr API from Rust should
> depend on `sonarr-core` directly.

Each operation is a type implementing `Operation`. Its `Spec` names the
operation for each adapter (a `CliFace` with the `cli` feature, an `McpFace`
with the `mcp` feature), declares its safety `Policy`, its default `View`
and whether it queues a Sonarr command. `Operation::call` runs the typed
parameters against a `SonarrClient` through its resource handles and returns
what Sonarr sent.

`visit` walks every operation in command-group order; each adapter
implements `Visitor` to build its command tree or tool router from it.

The policy is the only source of the MCP tool annotations and says which
operations are destructive. Every call of a destructive operation is confirmed
unless the operation overrides `Operation::needs_confirmation`: a series update
asks only when it moves files. The policy is always one of the presets on
`Policy`: `READ`, `SEARCH`, `CLOSED_CREATE`, `CLOSED_UPDATE`, `EXTERNAL_CREATE`,
`EXTERNAL_UPDATE`, `EXTERNAL_ACTION`, `DESTRUCTIVE_UPDATE`,
`DESTRUCTIVE_EXTERNAL_ACTION`, `DELETE` and `PROCESS_ACTION`.

## Installation

```toml
[dependencies]
sonarr-catalog = "0.1"
```

## Features

- `cli`: the CLI face of every operation (command path and help text).
- `mcp`: the MCP face of every operation (tool name, title and description),
  and `mcp::McpOperation`: each tool's typed arguments, how they become the
  operation's parameters, and its typed result, compact unless the caller
  asks for `verbose` records. `Visitor::tool` receives every operation with
  an MCP tool.
- `v5`: operations that need Sonarr v5. Off by default: `/api/v5` exists
  only on Sonarr v5 servers.

Without `cli` and `mcp` the crate carries no adapter metadata and depends
on neither `clap` nor `schemars`.

## Example

```rust
use sonarr_catalog::{Operation, Visitor, visit};

struct Destructive(usize);

impl Visitor for Destructive {
    fn operation<O: Operation>(&mut self) {
        if O::SPEC.policy.is_destructive() {
            self.0 += 1;
        }
    }
}

let mut destructive = Destructive(0);
visit(&mut destructive);
assert!(destructive.0 > 0);
```

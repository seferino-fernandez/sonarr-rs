# sonarr-rs

[![crates.io](https://img.shields.io/crates/v/sonarr-cli.svg)](https://crates.io/crates/sonarr-cli)
[![docs.rs](https://img.shields.io/docsrs/sonarr-core)](https://docs.rs/sonarr-core)
[![CI](https://github.com/seferino-fernandez/sonarr-rs/actions/workflows/pr-check.yml/badge.svg?branch=main)](https://github.com/seferino-fernandez/sonarr-rs/actions/workflows/pr-check.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A command-line tool and MCP server for people who run
[Sonarr](https://sonarr.tv). Manage your TV library from the terminal, with
table, JSON or CSV output you can pipe into scripts, or let an LLM client such
as Claude work with it through an MCP server that can be locked to read-only
and asks for confirmation before destructive tools when the client supports it. Use it where you would otherwise
click through the web UI or hand-write `curl` against the API. Both ship as
prebuilt binaries for macOS, Linux and Windows. Underneath is `sonarr-core`, a typed async Rust client you can use on its own.

![sonarr looking up, adding and listing series, then piping JSON into jq](assets/demo.gif)

**Scope.** Speaks Sonarr's v3 API, which Sonarr v3, v4 and v5 servers all
serve. Endpoints that exist only in `/api/v5` are behind the off-by-default
`v5` cargo feature, because Sonarr v5 is still in beta. The MCP server
speaks stdio only. The CLI and MCP server cover a curated set of operations,
not every endpoint; the library's raw request reaches the rest.

sonarr-rs is an unofficial project, not affiliated with or endorsed by the
Sonarr team.

## Installation

Install prebuilt binaries with Homebrew (macOS and Linux):

```bash
brew install seferino-fernandez/tools/sonarr
brew install seferino-fernandez/tools/sonarr-mcp
```

Or with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall sonarr-cli
cargo binstall sonarr-mcp
```

Or build from [crates.io](https://crates.io/):

```bash
cargo install sonarr-cli
cargo install sonarr-mcp
```

The `sonarr-cli` crate installs the `sonarr` binary. To use the library, add
`sonarr-core = "0.1"` to `[dependencies]`. From a checkout, `just install`
builds and installs both binaries.

To build with the Sonarr v5 endpoints, enable the `v5` feature:
`cargo install sonarr-cli --features v5`.

## Quick start

Point the CLI at your Sonarr and check that it answers:

```shell
export SONARR_BASE_URL=http://localhost:8989
export SONARR_API_KEY=your-api-key   # Sonarr: Settings > General > API Key
sonarr status
sonarr series list
```

To give Claude Code access to the same server, save the API key to a file and
register `sonarr-mcp` with both variables set, read-only to start with:

```shell
claude mcp add sonarr \
  -e SONARR_BASE_URL=http://localhost:8989 \
  -e SONARR_API_KEY_FILE=/path/to/sonarr-api-key \
  -e SONARR_MCP_READ_ONLY=true \
  -- sonarr-mcp
```

Without an API key the server exits at startup. Drop `SONARR_MCP_READ_ONLY` to
allow writes. [MCP server](#mcp-server) covers other clients.

From a checkout, build and test with `just build` and `just test`, and run the
CLI with `cargo run -p sonarr-cli -- status`.

## Crates

| Crate            | Description                                          |
| ---------------- | ---------------------------------------------------- |
| `sonarr-core`    | Async Sonarr API client library                      |
| `sonarr-catalog` | Internal operation catalogue shared by `sonarr-cli` and `sonarr-mcp` |
| `sonarr-cli`     | Terminal CLI (`sonarr`)                              |
| `sonarr-mcp`     | MCP server (`sonarr-mcp`) for LLM clients            |

The CLI and the MCP server both depend on the core library, so request, auth,
config, and error handling live in one place, and on the catalogue, where an
operation is declared once and exposed by both, unless one of them needs its
own form:

```text
        sonarr-core
          ├── models/  (request and response schemas)
          └── SonarrClient + Config + Error  (one request seam; a raw request for endpoints without a method)
                   |
             sonarr-catalog
             (one Operation per CLI command and MCP tool)
              /        \
       sonarr-cli     sonarr-mcp
       (clap CLI)   (rmcp: stdio)
```

## API client

`sonarr-core` is an async client built on `reqwest`. `SonarrClient` has typed
methods for the common operations, grouped into handles such as
`client.series()`, `client.queue()` and `client.commands()` (which can also
wait for a queued command to finish), `client.providers::<K>()` covers the
five provider kinds, and `client.request(method, segments)` builds a raw
request for any other path, such as `["api", "v3", "system", "task"]`. Every call goes through
one seam that adds the API key, never follows a redirect, and maps failures to
a typed `Error`.

```rust,ignore
use sonarr_core::{Config, ConfigOverrides, SonarrClient};

let client = SonarrClient::from_config(&Config::load(ConfigOverrides::default())?)?;
let status = client.system().status().await?;
```

The request and response models in `crates/sonarr-core/src/models/` are owned,
hand-maintained code. The [`sonarr-core` README](crates/sonarr-core/README.md)
covers errors, features, secrets and examples.

## CLI

`sonarr` covers the library (series, episodes, episode files), activity
(queue, history, blocklist, wanted, commands, manual import), providers,
profiles, custom formats, settings and system tasks. Output is
`-o/--output table|json|csv`, except for the few commands that print only JSON;
data goes to stdout and logs to stderr, so JSON and CSV output is safe to pipe. The
[`sonarr-cli` README](crates/sonarr-cli/README.md) lists every command.

```shell
sonarr series lookup "the wire"
sonarr --output json queue list | jq '.items[]'
sonarr indexers update indexer.json   # "********" keeps the stored apiKey
```

### Exit codes

| Code | Meaning |
| ---- | ------- |
| `0`  | Success, including `--help`, `--version`, and a reader that closes the pipe early (`sonarr series list \| head`). |
| `1`  | A runtime failure: invalid input, configuration, connection, or an error from Sonarr. |
| `2`  | A usage error: the command line does not parse (unknown command or flag, missing or invalid argument), `--output` asks for a format the command cannot print, such as `--output csv` for a schema, or a destructive command was not confirmed (no terminal and no `--yes`, or an answer other than `y`). Nothing is sent to Sonarr. |
| `3`  | A check ran and reported a failure: a provider `test` or `test-all` with an invalid result, or `system health` with an error. The result is still printed. |
| `4`  | Sonarr queued the work as a command that runs in the background (for example `commands series-search` or `manual-import commit`). The receipt says `"queued": true` and lists the command under `commandIds`; follow it with `sonarr commands get <id>`. |

A failure is reported on stderr as `sonarr: <message>`, followed by one
`  caused by: <cause>` line per underlying cause. When Sonarr rejects a request
(400, 409 or 422), the message ends with the reason it gave; no other part of a
response body is shown. When Sonarr may have applied a change even though the
request failed, a `  hint:` line says to check before retrying.

A write that queues a command or returns no resource, such as a delete, prints a
[receipt](crates/sonarr-cli/README.md#mutation-receipts); any other write prints
what Sonarr returned, usually the saved resource. Tables fit the terminal
when stdout is one and never wrap when it is piped; a long cell ends in `…`.
Control characters other than line breaks in tables, cards and error messages are
shown as escapes such as `\u{1b}`; JSON, CSV and the text of a log file are not
changed.
Colour follows `NO_COLOR`, `CLICOLOR` and `CLICOLOR_FORCE`, and `TZ=UTC`
shows times in UTC.

### Shell completions

`sonarr` and `sonarr-mcp` both generate completions. The examples use
`sonarr`; substitute `sonarr-mcp` for the server.

**Static**: generate a script once and install it where your shell looks for
it. Re-generate it after an upgrade. Every shell is supported:

```shell
sonarr completions bash | sudo tee /usr/share/bash-completion/completions/sonarr
sonarr completions zsh > ~/.zsh/completions/_sonarr
sonarr completions fish > ~/.config/fish/completions/sonarr.fish
sonarr completions nushell > ~/.config/nushell/completions/sonarr.nu
sonarr completions powershell >> $PROFILE
sonarr completions elvish >> ~/.config/elvish/rc.elv
```

**Dynamic**: the binary answers completion requests itself when the `COMPLETE`
environment variable is set, so completions follow upgrades without
re-generating. Add one line to your shell's startup file. Nushell has static
completions only.

```shell
echo 'source <(COMPLETE=bash sonarr)' >> ~/.bashrc
echo 'source <(COMPLETE=zsh sonarr)' >> ~/.zshrc
echo 'COMPLETE=fish sonarr | source' >> ~/.config/fish/completions/sonarr.fish
echo '$env:COMPLETE = "powershell"; sonarr | Out-String | Invoke-Expression; Remove-Item Env:\COMPLETE' >> $PROFILE
echo 'eval (E:COMPLETE=elvish sonarr | slurp)' >> ~/.config/elvish/rc.elv
```

### Man pages

Both binaries write ROFF man pages for themselves and every subcommand into a
directory, which is created if missing:

```shell
sonarr man ~/.local/share/man/man1
sonarr-mcp man ~/.local/share/man/man1
man sonarr-series
```

## MCP server

`sonarr-mcp` implements MCP **2026-07-28** (`rmcp 3.x`) and exposes the
operation catalogue as Sonarr tools to local LLM clients, such as Claude
Desktop and Claude Code, over stdio. Older clients still negotiate down: the
server accepts every protocol version rmcp knows. Provider, settings and
log-file tools are one tool each, keyed by `kind`, `section` or `source`.
Every tool has a title, a closed input schema
(`additionalProperties: false`) and an output schema. List results are compact
unless asked for `verbose` records, paged tools take `page` and `page_size`
(1 to 100, default 25), and tool results are capped to a configurable byte
budget. The [`sonarr-mcp` README](crates/sonarr-mcp/README.md) lists the
tools.

Register it with your client as a stdio server. For Claude Desktop
(`claude_desktop_config.json`) or a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "sonarr": {
      "command": "sonarr-mcp",
      "env": {
        "SONARR_BASE_URL": "http://localhost:8989",
        "SONARR_API_KEY_FILE": "/path/to/sonarr-api-key"
      }
    }
  }
}
```

For Claude Code, pass the same variables with `-e`, as in
[Quick start](#quick-start). Prefer `SONARR_API_KEY_FILE` or `config.toml` to
an API key in the client's config.

**Read-only mode**: `sonarr-mcp --read-only`, `SONARR_MCP_READ_ONLY=true` or
`[mcp] read_only = true` lists and allows only tools annotated read-only.
Any other tool returns a `read_only:` tool error before its arguments are
checked or a request is sent. A tool without the annotation counts as not
read-only.

**Confirmation**: destructive tools (deletes, bulk deletes, backup restore,
restart, shutdown, file moves and renames, running arbitrary commands) ask the
user to confirm through form elicitation when the client supports it (stateless MRTR confirmation for
MCP 2026-07-28+ clients, or form elicitation for MCP 2025-06-18 clients). With
the default `[mcp] confirm_destructive = "auto"`, clients without that
capability run them directly; `"require"` refuses them instead and `"off"`
never asks (`SONARR_MCP_CONFIRM_DESTRUCTIVE` takes the same values).

## Configuration

Both binaries read the same configuration. Each key resolves from the highest
layer that sets it:

1. a command-line flag (`--base-url`, `--api-key`, `--config`, and
   `--read-only` for `sonarr-mcp`);
2. its `SONARR_*` environment variable;
3. for the API key only, `SONARR_API_KEY_FILE`;
4. `config.toml`;
5. the built-in default.

Only the winning API key source is read, and a blank winning key is an error.
The config file is `--config <PATH>`, else `SONARR_CONFIG`, else
`sonarr/config.toml` under the platform config directory when that file
exists, else `~/.config/sonarr/config.toml`. A missing file is skipped.

| TOML key                   | Environment variable                | Default                 |
| -------------------------- | ----------------------------------- | ----------------------- |
| `base_url`                 | `SONARR_BASE_URL`                   | `http://localhost:8989` |
| `api_key`                  | `SONARR_API_KEY`                    | none                    |
| `api_key_file`             | `SONARR_API_KEY_FILE`               | none                    |
| `log.level`                | `SONARR_LOG_LEVEL`                  | `error` for `sonarr`, `info` for `sonarr-mcp` |
| `http.timeout_secs`        | `SONARR_HTTP_TIMEOUT_SECS`          | `30`                    |
| `http.transfer_timeout_secs` | `SONARR_HTTP_TRANSFER_TIMEOUT_SECS` | `300`                 |
| `mcp.max_response_bytes`   | `SONARR_MCP_MAX_RESPONSE_BYTES`     | `65536` (64 KiB)        |
| `mcp.confirm_destructive`  | `SONARR_MCP_CONFIRM_DESTRUCTIVE`    | `auto`                  |
| `mcp.read_only`            | `SONARR_MCP_READ_ONLY`              | `false`                 |

The API key is sent to Sonarr as the `X-Api-Key` header. Prefer
`SONARR_API_KEY`, `SONARR_API_KEY_FILE` or the config file to `--api-key`,
which other users can see in process listings. Some layer must supply an API
key. `http.timeout_secs` limits a JSON request and `http.transfer_timeout_secs`
a download or upload, in whole seconds above zero; connecting is always limited
to 10 seconds. Every request speaks `/api/v3`; there is no setting for the API
version.
The `mcp.*` keys apply to `sonarr-mcp` only.
[`config.toml.example`](config.toml.example) shows every key.

## Logging

Logs go to stderr, coloured only when stderr is a terminal and `NO_COLOR` is
unset. Both binaries take `-v`/`--verbose` and `-q`/`--quiet`:

- `-q` silent
- `-v` warn, `-vv` info, `-vvv` debug, `-vvvv` trace

Without a flag, both use `[log] level` from the config file or
`SONARR_LOG_LEVEL`, which wins over the file; an invalid level prints one
warning and is ignored. With neither, `sonarr` reports only errors and
`sonarr-mcp` reports `info`. `sonarr` logs only its own crates
(`sonarr_core`, `sonarr_cli`). Setting
`RUST_LOG` overrides all of these, for example
`RUST_LOG=sonarr_core=trace,reqwest=debug`. `sonarr-mcp` never logs the MCP
library below `info`, because its messages hold tool arguments and results.

## Contributing and security

[CONTRIBUTING.md](CONTRIBUTING.md) covers the toolchain and the `just verify`
gate. Report a vulnerability privately as described in
[SECURITY.md](SECURITY.md), not in a public issue.

## License

[MIT](LICENSE)

# sonarr-mcp

MCP server exposing the Sonarr API as tools for LLM clients.

Built on [rmcp](https://github.com/modelcontextprotocol/rust-sdk) 3.x and [sonarr-core](https://docs.rs/sonarr-core).

Implements the MCP [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28)
specification, and negotiates down to every earlier version `rmcp` supports.

## Installation

Install `sonarr-mcp` from crates.io:

```bash
cargo install sonarr-mcp
```

From a checkout, `just install-mcp` builds and installs it. The workspace
README covers [registering the server](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#mcp-server) with a
client, [shell completions](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#shell-completions),
[man pages](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#man-pages),
[configuration](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#configuration) and
[logging](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#logging).

## Transport

`sonarr-mcp` speaks MCP over stdio. Configure it as a local server in Claude
Desktop, Claude Code, or any other MCP client that launches the server as a
subprocess.

### Tool safety

Every call is checked in order: the read-only gate, undeclared argument keys,
argument decoding, then confirmation, so a malformed call never prompts the
user and a refused call never reaches Sonarr. Destructive tools require
confirmation from clients that advertise form elicitation: 2026-07-28+ clients
receive a stateless MRTR confirmation (bound to the tool and a SHA-256 hash of
its arguments, expiring after 300 seconds and accepted once; a declined one can
be answered again), and 2025-06-18 clients receive a form elicitation request
with the same 300-second timeout; cancelling the call while it is pending means
the tool never runs, whatever the prompt is answered. `sonarr_update_series` is
marked destructive but asks only when `move_files` is true.
`[mcp] confirm_destructive` (or `SONARR_MCP_CONFIRM_DESTRUCTIVE`) chooses the policy: `auto` (the default)
confirms when the client can and otherwise runs the tool, `require` refuses
destructive tools from clients that cannot confirm, and `off` never asks. Every
refusal is a tool error.

## Quick start

```shell
SONARR_BASE_URL=http://localhost:8989 SONARR_API_KEY=your-api-key sonarr-mcp
```

## Tools

One tool per operation of the shared operation catalogue, named for its verb
and noun, such as `sonarr_list_series`. Each tool carries a sentence-case title, annotations
from its operation's safety policy, a closed input schema and an output
schema. MCP `tools/list` is the authoritative list; the server instructions
hold only the rules every tool shares, and each tool's own guidance is in its
description.

Results are structured JSON. List tools return
`{items, count, page?, page_size?, total_records?}` with compact items; pass
`verbose: true` for whole records. Paged tools take `page` (from 1) and
`page_size` (1 to 100, default 25); an out-of-range value is refused before any
request. Writes without a body return a receipt `{ids?, count}`.

| Area | Tools |
| ---- | ----- |
| Series | `sonarr_list_series`, `sonarr_get_series`, `sonarr_lookup_series`, `sonarr_add_series`, `sonarr_update_series`, `sonarr_set_series_monitored`, `sonarr_set_season_monitoring`, `sonarr_delete_series`, `sonarr_bulk_edit_series`, `sonarr_bulk_delete_series`, `sonarr_preview_series_rename` |
| Episodes and files | `sonarr_list_episodes`, `sonarr_get_episode`, `sonarr_set_episodes_monitored`, `sonarr_list_episode_files`, `sonarr_get_episode_file`, `sonarr_update_episode_file`, `sonarr_bulk_update_episode_files`, `sonarr_delete_episode_file`, `sonarr_bulk_delete_episode_files`, `sonarr_list_calendar` |
| Activity | `sonarr_list_wanted_missing`, `sonarr_list_wanted_cutoff`, `sonarr_list_queue`, `sonarr_get_queue_status`, `sonarr_grab_queue_item`, `sonarr_grab_queue_items`, `sonarr_remove_queue_item`, `sonarr_remove_queue_items`, `sonarr_list_history`, `sonarr_list_history_by_series`, `sonarr_retry_history_item`, `sonarr_list_blocklist`, `sonarr_remove_blocklist_item`, `sonarr_clear_blocklist` |
| Commands | `sonarr_list_commands`, `sonarr_get_command`, `sonarr_cancel_command`, `sonarr_search_series`, `sonarr_search_episodes`, `sonarr_search_season`, `sonarr_search_missing`, `sonarr_search_cutoff_unmet`, `sonarr_refresh_series`, `sonarr_rescan_series`, `sonarr_sync_rss`, `sonarr_rename_files`, `sonarr_run_command` |
| Releases and imports | `sonarr_search_releases`, `sonarr_grab_release`, `sonarr_parse_title`, `sonarr_list_manual_import`, `sonarr_reprocess_manual_import`, `sonarr_commit_manual_import` |
| Providers | `sonarr_list_providers`, `sonarr_get_provider`, `sonarr_get_provider_schema`, `sonarr_create_provider`, `sonarr_update_provider`, `sonarr_bulk_edit_providers`, `sonarr_bulk_delete_providers`, `sonarr_test_provider`, `sonarr_test_all_providers`, `sonarr_delete_provider` |
| Settings | `sonarr_get_settings`, `sonarr_update_settings`, `sonarr_get_naming_examples` |
| Profiles and lists | quality, language, delay and release profiles, root folders, tags, custom formats, auto tagging, import-list exclusions, remote path mappings and quality definitions, such as `sonarr_list_quality_profiles` or `sonarr_create_custom_format` |
| System | `sonarr_get_system_status`, `sonarr_get_api_info`, `sonarr_list_health_checks`, `sonarr_list_disk_space`, `sonarr_list_tasks`, `sonarr_get_task`, `sonarr_list_updates`, `sonarr_list_backups`, `sonarr_restore_backup`, `sonarr_delete_backup`, `sonarr_restart_system`, `sonarr_shutdown_system`, `sonarr_list_logs`, `sonarr_list_log_files`, `sonarr_get_log_file`, `sonarr_list_languages`, `sonarr_list_indexer_flags` |

The provider tools take a `kind`: `indexer`, `download_client`, `import_list`,
`notification` or `metadata`; the bulk ones accept only the first three. The
settings tools take a `section`: `naming`, `media_management`, `indexer`,
`download_client` or `import_list`. The log-file tools take a `source`: `app`
(the default) or `update`.

`sonarr_add_series` takes the series' `tvdb_id`, from `sonarr_lookup_series`,
and refuses to add anything when Sonarr's lookup of that id returns no series
with exactly that id.

### `v5` feature

Building with the off-by-default `v5` cargo feature
(`cargo install sonarr-mcp --features v5`) adds
`sonarr_get_statistics`, `sonarr_list_season_history`,
`sonarr_list_episode_history`, `sonarr_list_release_decisions` and
`sonarr_update_season` for Sonarr v5 (`/api/v5`). Each checks
the server's version first and, on a server older than v5, returns a
`requires Sonarr v5` tool error without sending the request.

### Secrets

No value in a result is masked: what Sonarr returns is what the client receives.
Sonarr itself sends `********` in place of a provider's `password` and `apiKey`
fields, but not of other credentials, such as a user name, a webhook header or a
key inside a release's download URL. Those reach the MCP client and its model.
The server never logs tool arguments, results or your API key.

`sonarr_create_provider` and `sonarr_update_provider` take the whole provider in
`resource`. Where Sonarr sent `********`, leave it in place on
update to keep the stored secret, but supply the real value on create, where a
`********` field is rejected before anything is sent. `force_save` saves despite
validation warnings or a failing connection test.

Keeping a secret `********` on update locks every other `fields[]` value,
`implementation` and `configContract`: if any of them differs from the stored
provider, the update is refused before it is sent, naming the masked secret and
the changed keys, so a stored secret is never sent to a changed destination. To
change them, send the real secret value in place of `********`. Top-level settings
such as `name`, `enable`, `priority` and `tags` may change alongside a masked
secret. A `CustomScript` notification makes Sonarr run the executable at its
`path` on the Sonarr host whenever a selected event fires, so creating or
updating one configures host-side execution.

## Configuration

`sonarr-mcp` reads the same configuration as the CLI, described under
[Configuration](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#configuration) in the workspace README, plus
an `[mcp]` table:

| TOML key                  | Environment variable             | Default | Meaning |
| ------------------------- | -------------------------------- | ------- | ------- |
| `mcp.max_response_bytes`  | `SONARR_MCP_MAX_RESPONSE_BYTES`  | 64 KiB  | Size cap in bytes of a whole tool result, success or error. |
| `mcp.confirm_destructive` | `SONARR_MCP_CONFIRM_DESTRUCTIVE` | `auto`  | `auto`, `require` or `off`: when destructive tools ask for confirmation. |
| `mcp.read_only`           | `SONARR_MCP_READ_ONLY`           | `false` | Allow only explicitly read-only tools; `--read-only` turns it on. |

`SONARR_MCP_READ_ONLY` accepts `true` or `false`; other values are rejected
without echoing them. A read-only tool's result larger than `max_response_bytes`
becomes a `response_too_large` tool error with its size, the limit and a hint to
narrow the call. Any other tool's success stays a success: it becomes a receipt
with the record's id, name and status, or a list's count, ids and test outcomes,
and a `response_omitted` note not to repeat the call. A configuration error is
printed as `sonarr-mcp: <message>` and the server exits with status 1.
Read-only mode lists and resolves only tools whose advertised `read_only_hint`
is `true`. Other known tools return a `read_only:` tool error before argument
validation, confirmation, or any request to Sonarr. Missing hints fail closed.

# Sonarr MCP server

Tools for one Sonarr server's API. Each tool's description says what it does
and what it needs; these rules hold for every tool.

- Ids: never guess one. Take it from a list, get or lookup tool's result. Ids
  are positive integers; a TVDB id comes from a series lookup.
- Writes: send whole objects. Fetch the record, edit it and send it all back
  with its `id`. A secret shown as `********` keeps the stored value on update
  and is refused on create. Sonarr uses a kept secret with the new settings, so
  a changed host or URL receives it.
- Destructive tools (annotated `destructiveHint`) ask the user to confirm when
  the client supports form elicitation; a description may limit that to some
  calls. Arguments are checked first, so a malformed call fails with
  `invalid_arguments` and no prompt. A declined confirmation can be answered
  again; a used one cannot be replayed.
- Queued tools (searches, refreshes, imports, commands) return a command at
  once. The work runs in the background: poll the command by its `id` until
  its status is `completed` or `failed`.
- Size: every result is capped (64 KiB by default). Lists return compact
  summaries; pass `verbose: true` for whole records. Paged lists take `page`
  (from 1) and `page_size` (1 to 100, default 25) and report `total_records`.
  When a read is too large, narrow the query or lower `page_size`. A write with
  `response_omitted` in its result succeeded: do not repeat it.
- Read-only mode lists only the tools that never change Sonarr; any other tool
  is refused with a `read_only` error.
- Errors are tool results: read the message, which includes what Sonarr said
  when Sonarr answered, fix the arguments and retry.
  Nothing reaches Sonarr when arguments are refused.

# sonarr-cli

Terminal CLI for the [Sonarr](https://sonarr.tv) API, built on [sonarr-core](https://docs.rs/sonarr-core).

## Installation

Install `sonarr-cli` from crates.io (provides the `sonarr` binary):

```bash
cargo install sonarr-cli
```

From a checkout, `just install-cli` builds and installs it. The workspace
README covers [exit codes](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#exit-codes),
[shell completions](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#shell-completions),
[man pages](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#man-pages),
[configuration](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#configuration) and
[logging](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#logging).

## Commands

Commands are `sonarr <noun> <verb>`, with plural nouns and the verbs `list`,
`get`, `create`, `update`, `delete`, `bulk-edit`, `bulk-delete`, `test`,
`test-all` and `schema` plus a few domain actions. A command's main id is
positional; other ids are `--<noun>-id` flags. Every group needs a
subcommand. `--help` on a command lists its arguments, and `--help` on
`series list`, `series get`, `series add`, `series delete`, `queue list`,
`releases search`, `commands run` and `settings update` ends with examples.

Global options, accepted before or after the command: `-o/--output
table|json|csv` (default `table`, also when piped), `--config`, `--base-url`,
`--api-key`, `-v/-q` and `-y/--yes`.

Destructive commands (deletes, restores, restarts, shutdowns, file moves and
renames, and `commands run`, which can queue any Sonarr command) ask `[y/N]` on stderr when
stdin is a terminal. Without a terminal they refuse with exit status 2 unless
`--yes` is given. `series update` asks only with `--move-files`.

| Command                       | Description                                            |
| ----------------------------- | ------------------------------------------------------ |
| `status`                      | Server status (shortcut for `system status`).          |
| `series list\|get\|lookup`    | List series (`--tvdb-id`), show one, or search TVDB/indexers; `--include-season-images` on list/get. |
| `series add`                  | Add a looked-up series to the library.                  |
| `series update`               | Replace a series from a complete JSON file or `-` (id read from the body); `--move-files` moves its files to a new path. |
| `series monitor\|delete`      | Toggle monitoring or delete a series (`delete --delete-files --add-import-list-exclusion`). |
| `series bulk-edit\|bulk-delete` | Edit settings or delete several series at once.       |
| `series season-pass`          | Set series and season monitoring from a JSON file or `-`. |
| `series rename-preview`       | Preview the renames `commands rename` would apply (read-only; `--season` narrows). |
| `episodes list\|get`          | Episodes by `--series-id` (`--season`), repeatable `--episode-id` or `--episode-file-id`, or a single episode. |
| `episodes monitor`            | Set whether episodes are monitored.                     |
| `episode-files list\|get\|delete` | Episode files by `--series-id` or repeatable `--episode-file-id`, one file, or delete a file. |
| `episode-files update\|bulk-edit\|bulk-delete` | Edit one file's quality, release group or scene name; bulk-edit any file metadata; delete several files. |
| `system status\|health\|disk-space` | Server version, health warnings, disk space.      |
| `system api-info`             | The server's current and deprecated API versions.       |
| `system restart\|shutdown`    | Restart or shut down Sonarr (it answers first; no waiting). |
| `tasks list\|get`             | Scheduled tasks with their interval and last/next run.  |
| `quality-profiles list\|get\|create\|update\|delete\|schema` | Manage quality profiles. |
| `language-profiles list\|get` | List or get language profiles (Sonarr v3 only).         |
| `languages list`              | List the languages Sonarr recognizes; their ids appear in custom-format, release-profile and episode-file JSON. Not language profiles. |
| `indexer-flags list`          | List indexer flags; each id is a bit value, and an episode file's `indexerFlags` is the sum of its flags' ids. |
| `root-folders list\|get\|create\|delete` | Manage root folders.                          |
| `tags list\|get\|create\|delete\|update` | Manage tags.                                  |
| `tags details\|detail`        | Show tags and every attached entity category.           |
| `updates list`                | List available application updates.                     |
| `backups list\|delete\|restore` | List or delete backups; restore one by id or from `--file <PATH>`. |
| `calendar list`               | Episode calendar (today..+7d by default; --start/--end/--unmonitored; repeatable `--tag` id or label; `--include-episode-file`/`--include-episode-images`). |
| `queue list\|status\|get\|grab\|delete` | Inspect and act on the download queue; `list` filters by repeatable `--series-id`/`--status`/`--quality`/`--language` and `--protocol`. |
| `queue bulk-grab <IDS>...`, `queue bulk-delete --ids <IDS>` | Grab or remove several queue items at once.           |
| `history list\|retry`         | Grab/import/failure history (`list` filters by repeatable `--series-id`/`--event-type`/`--quality`/`--language`, `--episode-id` and `--download-id`); retry marks a grab failed. |
| `history series <SERIES_ID>`  | Full, unpaged history for one series (`--season`, `--event-type`, `--include-series`, `--include-episode`). |
| `blocklist list\|delete\|clear` | View and clear the blocklist; `list` filters by repeatable `--series-id`/`--protocol`. |
| `logs list\|files\|file`      | Read log entries, list log files, or read file contents. |
| `wanted missing\|cutoff`      | Missing and cutoff-unmet episodes.                      |
| `commands list\|get\|cancel`  | Monitor and cancel Sonarr commands.                     |
| `commands series-search\|episode-search\|season-search\|missing-search\|cutoff-search` | Trigger searches. |
| `commands refresh\|rescan\|rss-sync\|rename` | Refresh/rescan library, RSS sync, rename files. |
| `commands run <NAME> [--body <JSON>]` | Queue any Sonarr command by name (fire-and-forget; poll with `commands get`). |
| `releases search\|grab`       | Interactive indexer search by `--episode-id`, or by `--series-id` with `--season`; grab a release. |
| `releases parse <TITLE> [--path <PATH>]` | Show how Sonarr parses a release title (read-only); diagnose grabs and scoring. |
| `manual-import list\|reprocess\|commit` | List manual-import candidates, re-evaluate them (imports nothing), or queue their import (`--file` and `--import-mode` required). |
| `indexers list\|get\|schema\|create\|update\|test\|test-all\|delete` | Manage indexers (secrets redacted). |
| `download-clients list\|get\|schema\|create\|update\|test\|test-all\|delete` | Manage download clients (secrets redacted). |
| `notifications list\|get\|schema\|create\|update\|test\|test-all\|delete` | Manage notification connections (secrets redacted). |
| `metadata list\|get\|schema\|create\|update\|test\|test-all\|delete` | Manage metadata providers (secrets redacted). |
| `import-lists list\|get\|schema\|create\|update\|test\|test-all\|delete` | Manage import lists (secrets redacted). |
| `indexers\|download-clients\|import-lists bulk-edit\|bulk-delete` | Edit settings or tags on, or delete, several providers at once. |
| `exclusions list\|get\|create\|update\|delete`, `exclusions bulk-delete --ids <IDS>` | Manage import-list exclusions; `list` is paged, create/update read JSON from a file or `-`. |
| `custom-formats list\|get\|schema\|create\|update\|delete\|bulk-edit\|bulk-delete` | Manage custom formats; create/update read JSON from a file or `-`; `bulk-edit` sets "include when renaming" on several at once. |
| `auto-tagging list\|get\|schema\|create\|update\|delete` | Manage auto-tagging rules, which tag series matching their specifications; create/update read a complete JSON object from a file or `-`. |
| `remote-path-mappings list\|get\|create\|update\|delete` | Manage remote path mappings. |
| `settings get\|update <SECTION>` | Read or replace one settings section: `naming`, `media-management`, `indexer`, `download-client` or `import-list`. |
| `settings naming-examples`    | Preview rendered filenames for the saved naming settings or a candidate. |
| `delay-profiles list\|get\|create\|update\|delete\|reorder` | Manage delay profiles. |
| `release-profiles list\|get\|create\|update\|delete` | Manage release profiles. |
| `quality-definitions list\|get\|update\|bulk-edit\|limits` | Read quality definitions, replace one or several, and show the size limits. |
| `completions <SHELL>`         | Print a completion script (bash, elvish, fish, nushell, powershell, zsh). |
| `man <OUT_DIR>`               | Write man pages for every command.                      |

Paged lists take `--page` (from 1) and `--page-size` (default 50, at most 1000).

### `v5` feature

Building with the off-by-default `v5` cargo feature
(`cargo install sonarr-cli --features v5`) adds four read-only commands and one
season update for Sonarr v5 (`/api/v5`). Each checks the server's version first; on a server
older than v5 it exits non-zero with `sonarr: requires Sonarr v5; server version is <version>`
and sends nothing.

| Command | Description |
| ------- | ----------- |
| `statistics get` | Library-wide series, season, episode and file counts, with breakdowns per quality profile, quality and tag. Repeatable `--root-folder-path`, `--tag-id`, `--quality-profile-id` and `--series-type`, each with a `--*-not` switch to invert it, and `--monitored <true\|false>`. JSON output is the statistics object. |
| `history season <SERIES_ID> <SEASON_NUMBER>` | Full, unpaged history for one season (`--event-type`, `--include-series`, `--include-episode`). |
| `history episode <EPISODE_ID>` | Full, unpaged history for one episode (`--event-type`, `--include-series`, `--include-episode`). |
| `releases decisions` | Search indexers like `releases search` (same `--episode-id`, or `--series-id` with `--season`), adding Sonarr's `Decision` (`approved`, `temporarily rejected` or `rejected`) and its `Rejections` (each rejection's message, or its reason when there is none, joined with `; `). JSON output is Sonarr's releases as sent. |
| `series season-update <SERIES_ID> <SOURCE>` | Update one season's settings, such as monitoring, from a complete season JSON document (a file, or `-` for stdin) that includes its `seasonNumber`. JSON output is the updated season object. |

"Secrets redacted" uses `sonarr-core`'s redaction rules: provider fields whose
privacy is not `normal` (`password`, `apiKey`, `userName`) or whose name is a
sensitive key (such as an OAuth `accessToken`), and values under sensitive keys,
are printed as `********`. Discord, Slack and Webhook notification URLs match
none of these rules and are printed as Sonarr returns them.

Provider writes (indexers, download clients, notifications, import lists, metadata) read one
complete JSON resource from a file or `-`, and print the saved resource like `get`,
with secrets redacted. The redaction mask `********` decides the flow:

- Create: start from `schema --implementation <X> --output json` and fill in the real
  secret values. A field still holding `********` is rejected before any request,
  because a new provider has no stored secret to keep.
- Update: edit `get --output json` output (it carries the `id`) and leave `********`
  in place. Sonarr keeps the stored secret for a masked field; put in a new value to
  change it. Keeping a secret `********` locks every other `fields[]` value,
  `implementation` and `configContract`: if any of them differs from the stored
  provider, the update is refused before it is sent, naming the masked secret and
  the changed keys, so a stored secret is never sent to a changed destination. To
  change them, send the real secret value in place of `********`. Sonarr restores
  only `password` and `apiKey` fields, so `********` left in any other masked field,
  such as a `userName`, is refused too. Top-level settings
  such as `name`, `enable`, `priority` and `tags` may change alongside a masked
  secret. Updates must use Sonarr's exact camelCase key spelling (`id`, `fields`,
  `implementation`, `configContract`, and a field's `name`, `value` and `privacy`);
  a case variant of these keys is refused before any request.

`--force-save` saves even when Sonarr reports validation warnings or the provider's
connection test fails. When Sonarr rejects a save (HTTP 400), the error shows the
message of each validation failure, with credentials masked, and no other part of
the answer, such as an `attemptedValue`.

```shell
sonarr --output json indexers schema --implementation Newznab > newznab.json
# Set name, baseUrl and the real apiKey in newznab.json, then:
sonarr indexers create newznab.json
sonarr --output json download-clients get 2 > sabnzbd.json
# Edit sabnzbd.json, leaving "********" where the secrets are, then:
sonarr download-clients update sabnzbd.json --force-save
```

`bulk-edit` (indexers, download clients, import lists) applies the same settings to
every id in `--ids` and prints the updated providers like `list`. Each kind takes its
own flags (indexers: `--enable-rss`, `--enable-automatic-search`,
`--enable-interactive-search`, `--priority`; download clients: `--enable`, `--priority`,
`--remove-completed-downloads`, `--remove-failed-downloads`; import lists:
`--enable-automatic-add`, `--root-folder-path`, `--quality-profile-id`), plus `--tag`
with `--apply-tags add|remove|replace`. At least one edit flag is required. `bulk-delete
--ids` deletes several providers and prints a receipt:

```shell
sonarr indexers bulk-edit --ids 3,4 --enable-rss false --tag 2 --apply-tags add
sonarr import-lists bulk-delete --ids 5,6
```

`custom-formats bulk-edit --ids` sets `--include-custom-format-when-renaming true|false`
(required) on every custom format in `--ids` and prints them like `list`;
`custom-formats bulk-delete --ids` deletes several custom formats and prints a receipt:

```shell
sonarr custom-formats bulk-edit --ids 1,2,3 --include-custom-format-when-renaming true
sonarr custom-formats bulk-delete --ids 4,5
```

`auto-tagging schema` prints the specification templates as JSON (`--output table` or
`csv` is a usage error). To add a
rule, pick a template, fill in its `fields`, and send the rule with its `name`,
`tags` and `specifications` to `create`. `update` replaces the whole rule. Edit the JSON object
from `get --output json` and pass it directly to `update`, which reads the id from the body.

```shell
sonarr auto-tagging schema > templates.json
sonarr auto-tagging create rule.json
sonarr --output json auto-tagging get 3 > rule.json   # edit rule.json
sonarr auto-tagging update rule.json
```

Server status and library:

```shell
sonarr status
sonarr series list
sonarr series lookup "the wire"
```

Add a series (resolve by term, set profile + root folder):

```shell
sonarr series add "the wire" --quality-profile-id 1 --root-folder /tv --monitored
sonarr series bulk-edit --ids 7,12 --monitored true --tag 3 --apply-tags add
sonarr series bulk-delete --ids 21,34 --delete-files
```

Season pass: set series and season monitoring from a `SeasonPassResource` JSON
document. Adding `"monitoringOptions": {"monitor": "future"}` also makes Sonarr
rewrite episode monitoring for each listed series and recompute its season flags
from the result:

```shell
echo '{"series":[{"id":7,"monitored":true,"seasons":[{"seasonNumber":1,"monitored":false},{"seasonNumber":2,"monitored":true}]}]}' \
  | sonarr series season-pass -
```

Episodes / files for a series:

```shell
sonarr episodes list --series-id 7
sonarr episodes monitor --episode-ids 101,102 false
sonarr episode-files list --series-id 7
```

To edit an episode file, save the JSON object from `get --output json`, edit it
and pass it directly to `update` as a file or via `-` for stdin. Sonarr writes
`quality` always (so a document without it clears the quality), `releaseGroup` when it
is non-null, and `sceneName` when it is a scene title. It ignores `languages`,
`indexerFlags` and `releaseType`; use `bulk-edit` for those.

```shell
sonarr --output json episode-files get 101 > file.json
# edit "quality" / "releaseGroup" in file.json
sonarr episode-files update file.json
```

`bulk-edit` takes a JSON array and applies only the fields present in each element
(`languages`, `quality`, `releaseGroup`, `indexerFlags`, `releaseType`, and `sceneName`
when it is a scene title), so a sparse array of `id` plus the changed fields is valid.
It prints the updated files like `list`. Sonarr computes their `customFormats`,
`customFormatScore` and `qualityCutoffNotMet` against the first file's series, so re-`get`
files of other series for accurate values. `bulk-delete` deletes the files from disk
(after confirmation), one request per series, and prints the shared receipt:

```shell
echo '[{"id":101,"releaseGroup":"NTb"},{"id":102,"releaseGroup":"NTb"}]' \
  | sonarr episode-files bulk-edit -
sonarr --yes episode-files bulk-delete --ids 101,102
```

`calendar list`, `queue list`, `history list` and `wanted missing|cutoff` embed each
record's series (and, for queue and history, its episode) by default;
`--help` shows `[default: true]`. Pass `--include-series false` or `--include-episode false` to
leave them out of the JSON. Other `--include-*` flags are off unless given.

```shell
sonarr --output json queue list --series-id 7 --series-id 9 --status downloading --protocol torrent | jq '.items[]'
sonarr --output json history list --event-type grabbed --include-series false | jq '.items[]'
sonarr calendar list --tag 1 --tag anime   # sent as tags=1,anime
```

`queue delete` and `queue bulk-delete` accept `true` or `false` for both
`--remove-from-client` and `--change-category`. Each omitted option leaves its query
parameter unset. Sonarr acts on `--change-category true` only with
`--remove-from-client false`, marking the download imported in the client.

```shell
sonarr queue delete 42 --remove-from-client false --change-category true
```

`settings naming-examples` previews the saved naming settings, or a candidate passed as
flags (`--standard-episode-format`, `--season-folder-format`, `--rename-episodes <bool>`
and the rest of the naming fields). Sonarr ignores every format flag unless `--id` is
non-zero, and any field left out takes an empty default, so start from
`settings get naming` and pass the whole candidate with its `--id`:

```shell
sonarr --output json settings get naming   # note "id" and the current formats
sonarr settings naming-examples --id 1 --rename-episodes true \
  --standard-episode-format '{Series Title} - S{season:00}E{episode:00} - {Episode Title}' \
  --daily-episode-format '{Series Title} - {Air-Date} - {Episode Title}' \
  --anime-episode-format '{Series Title} - S{season:00}E{episode:00} - {Episode Title}' \
  --series-folder-format '{Series Title}' --season-folder-format 'Season {season}' \
  --specials-folder-format 'Specials'
```

Diagnose a grab: see which series and episodes Sonarr matches a release title to, and
how it scores (read-only; nothing is grabbed). CSV prints a header row and one row of the card's fields:

```shell
sonarr releases parse "The.Expanse.S03E05.1080p.AMZN.WEB-DL.DDP5.1.H.264-NTb"
sonarr --output json releases parse "The.Expanse.S03E05.1080p.AMZN.WEB-DL.DDP5.1.H.264-NTb" | jq .customFormatScore
```

Run any Sonarr command by name. `--body` is an inline JSON object whose keys Sonarr
reads next to `name`; malformed JSON or a non-object is rejected before any request.
There is no client-side allowlist, so Sonarr rejects an unknown name. The command is
queued: it prints a receipt with `"queued": true` and the command id under
`commandIds`, exits with status 4, and you poll it with `sonarr commands get <id>`. Common
commands (examples, not a closed set): `Backup`, `CheckHealth`,
`DownloadedEpisodesScan` (`path`, effectively required: Sonarr accepts the command
without it and then fails the run; optional `downloadClientId`, `importMode` =
`auto`/`move`/`copy`), `RefreshMonitoredDownloads`, `ImportListSync` (optional
`definitionId`), `RenameFiles` (`seriesId`, `files` = episode-file ids) and
`ManualImport` (`files`, `importMode`; prefer `sonarr manual-import commit` below):

```shell
sonarr commands run Backup
sonarr commands run DownloadedEpisodesScan --body '{"path":"/downloads/complete/Show.S01E01","importMode":"copy"}'
sonarr commands get 52
```

Manual import, for downloads Sonarr could not import automatically, runs list ->
(optional) reprocess -> commit -> poll. `list` shows each candidate's series, episodes,
quality, languages, release group and rejections (`--folder`, `--download-id`,
`--series-id`, `--season`, `--filter-existing-files`; a series id makes Sonarr ignore the
folder and download id). `reprocess` re-evaluates edited items and prints them; it imports
nothing. Sonarr re-evaluates against each item's `seriesId` and `episodeIds`, which a
listed candidate does not carry (it has `series` and `episodes`), so set them before
reprocessing a candidate. `commit` queues Sonarr's `ManualImport` command, prints a
queued receipt and exits with status 4;
it takes items as `list -o json` or `reprocess -o json` print them, using `series.id` and
the ids of `episodes` when `seriesId` or `episodeIds` is absent. `--import-mode` is
required: `move` relocates the source files, `copy` copies (or hardlinks) them, and
`auto` copies files a download client is still seeding and moves the rest. Both read a
JSON array from a file. For stdin, use `manual-import reprocess -` or
`manual-import commit --file - --import-mode copy`. Follow the command ID in the receipt to check the import:

```shell
sonarr --output json manual-import list --download-id SABnzbd_nzo_abc123 > items.json
# Optional: set seriesId and episodeIds (or change quality) in items.json, then re-check.
sonarr --output json manual-import reprocess items.json > reprocessed.json
sonarr manual-import commit --file reprocessed.json --import-mode copy
sonarr commands get 51
```

Config & system:

```shell
sonarr quality-profiles list
sonarr root-folders create /tv
sonarr tags create favorites
sonarr tags details
sonarr tags update 3 --label favorites
```

Restore a backup, then restart. A restore never restarts Sonarr: it prints
`restartRequired` and a reminder on stderr, and the restored backup takes effect
only after `sonarr system restart`. `--file` uploads an archive (`.zip`, `.db` or
`.xml`; Sonarr checks the extension) instead of restoring a stored backup by id:

```shell
sonarr backups list
sonarr backups restore 7                  # or: sonarr backups restore --file ./sonarr_backup.zip
sonarr system restart
sonarr backups delete 3
```

## Output formats

`--output table|json|csv` (default: `table`) is a global flag. A command that prints only JSON,
such as `auto-tagging schema`, defaults to `json` and refuses `table` and `csv`.
Logs go to stderr, so stdout carries only structured data when `--output json` or
`--output csv` is active, which makes it safe to pipe.

Paged lists (`blocklist list`, `history list`, `queue list`, `logs list`,
`exclusions list`, `wanted missing` and `wanted cutoff`) return one page per invocation.
For example, `--output json` can return this page.

```json
{"items":[{"id":7}],"count":1,"page":1,"page_size":20,"total_records":137}
```

Use `jq '.items[]'` to read the records. `count` is the number on this page and
`total_records` is the total across all pages. The CLI omits each of `page`,
`page_size` and `total_records` when Sonarr omits it or returns null or a
negative value. Zero is preserved. Unpaged lists, including
`logs files` and `history series`, print bare arrays. Table and CSV output show one
row per record. Populated paged tables include a paging footer.

```shell
sonarr --output json series list | jq '.[] | {id, title}'
sonarr --output csv series list > series.csv
```

### Mutation receipts

Mutations that do not return a resource (deletes, `series bulk-edit`/`bulk-delete`/`season-pass`,
`queue grab`/`delete` and their `bulk-` forms, `history retry`, `commands cancel`,
`blocklist delete`/`clear`, `releases grab`) and commands that queue work in Sonarr print a
receipt in the selected format. `operation` is the subcommand as typed, `count` is the
number of ids affected or items submitted, and `queued` says whether Sonarr queued the work
as a background command (exit status 4):

| Receipt    | JSON | CSV / table columns |
| ---------- | ---- | ------------------- |
| With ids   | `{"operation": "delete", "seriesIds": [5], "count": 1, "queued": false}` | `Operation`, `Series ID`, `Count`, `Queued` |
| Queued     | `{"operation": "rss-sync", "commandIds": [12], "count": 1, "queued": true}` | `Operation`, `Command ID`, `Count`, `Queued` |
| Count only | `{"operation": "clear", "count": 12, "queued": false}` | `Operation`, `Count`, `Queued` |
| Release    | `{"operation": "grab", "guid": "...", "indexerId": 4, "queued": false}` | `Operation`, `GUID`, `Indexer ID`, `Queued` |

The ids key and column follow the command group: `queueItemIds` / `Queue Item ID`,
`episodeFileIds` / `Episode File ID`, and so on. CSV and table print one row per id,
repeating `Count` and `Queued` on each row.

Provider `test` and `test-all` (indexers, download clients, notifications, metadata, import lists)
follow `--output` too: JSON is `{"isValid", "validationFailures": [...]}` for `test` and an
array of `{"id", "name", "isValid", "validationFailures"}` for `test-all`, CSV is
`Valid,Property Name,Error Message` for `test` and `ID,Name,Valid,Failures` for
`test-all`.

## Configuration

`sonarr` reads `~/.config/sonarr/config.toml`, the `SONARR_*` environment
variables and the global `--config`, `--base-url` and `--api-key` flags, in the
precedence described under
[Configuration](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#configuration) in the workspace README.
Prefer `SONARR_API_KEY`, `SONARR_API_KEY_FILE` or the config file to
`--api-key`, which other users can see in process listings.

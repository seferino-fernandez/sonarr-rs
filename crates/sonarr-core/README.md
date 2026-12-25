# sonarr-core

Async Rust client library for the [Sonarr](https://sonarr.tv) v3 API.

Use it to drive Sonarr from Rust code: typed requests and responses, one
error type, and an API key that is never logged. To manage Sonarr
from a terminal, use [sonarr-cli](https://docs.rs/sonarr-cli) instead; to let
an AI agent manage it, use [sonarr-mcp](https://docs.rs/sonarr-mcp).

Build a `SonarrClient` with `SonarrClient::builder()` or, from loaded
settings, `SonarrClient::from_config(&config)`. Its operations are grouped
into handles borrowed from the client and named by verb:
`client.series().get(id)`, `client.queue().list(paging, query)`,
`client.commands().wait(id, options)`. The library and activity handles are
`series`, `episodes`, `episode_files`, `calendar`, `wanted`, `queue`,
`history`, `blocklist`, `releases`, `manual_import` and `commands`. Plain
create-read-update-delete resources share one generic `Resources` handle:
`tags`, `quality_profiles`, `delay_profiles`, `release_profiles`,
`root_folders` (no update), `remote_path_mappings`, `custom_formats`,
`auto_tagging` and `import_list_exclusions`, each with `list`, `get`,
`create`, `update` and `delete`. The other handles are `language_profiles`,
`languages`, `indexer_flags`, `quality_definitions`, `system`, `backups` and
`logs`. Config sections are `client.settings::<S>()`, with `S` from
`sonarr_core::client::settings::{Naming, MediaManagement, Indexer,
DownloadClient, ImportList}`.
`client.request(method, segments)` builds a raw request for an endpoint
without a typed method, with the client's authentication and the error
mapping described under [Errors](#errors). `Config` loads settings from TOML
and environment variables, while `models` contains the API request and
response types.

Use `client.providers::<K>()` for provider operations, with `K` from
`sonarr_core::client::providers::{Indexer, DownloadClient, Notification, ImportList, Metadata}`.
For example, `client.providers::<Indexer>().list().await?` lists indexers.
Bulk edit and delete are available only for indexers, download clients and import lists.

## Installation

Add `sonarr-core` to your `Cargo.toml`:

```toml
[dependencies]
sonarr-core = "0.1"
```

[Configuration](https://github.com/seferino-fernandez/sonarr-rs/blob/main/README.md#configuration) in the workspace README lists
every setting `Config::load` reads.

## Quick start

```rust,no_run
use sonarr_core::{Config, ConfigOverrides, SonarrClient};

#[tokio::main]
async fn main() -> Result<(), sonarr_core::Error> {
    let config = Config::load(ConfigOverrides::default())?;
    let client = SonarrClient::from_config(&config)?;

    let status = client.system().status().await?;
    println!("Sonarr version: {:?}", status.version);

    for series in client.series().list(None, None).await? {
        println!("{:?}", series.title);
    }
    Ok(())
}
```

Set the API key via `SONARR_API_KEY`, `SONARR_API_KEY_FILE`, or `api_key` in
`config.toml`.

## Optional features

- `config` (on by default): `Config`, the `config` and `env` modules, and
  `SonarrClient::from_config`. Pulls in `toml` and `dirs`. The builder works
  without it.
- `clap`: derive `clap::ValueEnum` for the model enums, with kebab-case values.
- `schema`: derive `schemars::JsonSchema` for the model enums, using Sonarr wire
  names, and for `UnknownFields`.
- `test-util`: `testing::InMemory`, a transport that answers from queued
  responses and records every request, for tests that run a client without a
  server (`SonarrClientBuilder::in_memory`), and `testing::api_error`, which
  builds the error for a status and body, for tests of code that handles errors.
  Not covered by semver.
- `v5`: see [The `v5` feature](#the-v5-feature).

Enums Sonarr sends keep a value this crate does not know in `Other`, so a
newer Sonarr never fails a whole response. Enums only the client sends
(`SortDirection`, `ApplyTags`, `ImportMode`) are closed and reject unknown
values. Input value lists and schemas omit `Other` and unsupported sentinels;
callers accepting user input should reject those variants. Sort direction
accepts `asc`/`desc` aliases and serializes them as `ascending`/`descending`.

Model fields are single `Option`s: a missing field and an explicit `null` both
read as `None`, and `None` is never written. Each resource keeps the properties
it does not model in `extra` (`UnknownFields`), so a fetched resource saved back
keeps them. Sonarr sends `0` for an id that points at nothing, such as the
`episodeFileId` of an episode without a file; a `LinkedId` field reads it as
`LinkedId::Unset` and writes it back as `0`. An `f64` field writes a whole number
without a decimal point, as Sonarr does; only a percentage that Sonarr sends as
`50.0` comes back as `50`.

## Errors

Methods whose `# Errors` section links here, and raw requests from
`SonarrClient::request`, send their request through one seam that maps
failures the same way:

- HTTP 401 is `Error::Authentication` and HTTP 403 is `Error::Forbidden`, each
  holding an `ApiError`.
- HTTP 429 is `Error::RateLimited`. `retry_after` is a `Duration` from the
  response's `Retry-After`, as delta-seconds or as the time left until an HTTP
  date, or 60 seconds when the header is missing or unparsable; `response` is the
  `ApiError`.
- A 3xx is `Error::Redirected` and is never followed, so the API key never
  reaches the redirect target. `location` keeps only the scheme, host and port
  of the `Location` header.
- Any other status outside 2xx is `Error::Api`. Its `ApiError` gives the
  status and the response body as Sonarr sent it, cut to its first 8192 bytes.
- A connect, request or transfer timeout is `Error::Timeout`, naming the limit
  that elapsed. Connecting is limited to 10 seconds, a JSON request to the
  builder's `timeout` (30 seconds by default), and a download or upload to its
  `transfer_timeout` (300 seconds by default).
- A path segment that is empty, `.` or `..` is `Error::InvalidInput` for the
  field `path`, and nothing is sent.
- Any other failure to send the request or read its response is
  `Error::Http`. Its cause, with the URL removed, is the error's `source()`.
- A 2xx body that cannot be decoded into the expected type is
  `Error::Deserialization`, naming the route template (such as
  `GET /api/v3/series/{id}`). Its `DeserializationError` keeps the line,
  column and kind of failure, never text from the body. An empty 2xx body
  decodes as JSON `null`, so it suits `()` and `Option<_>`. A raw request's
  `send_bytes` and `write_to` do not decode, so they never return this
  error.

By-id methods, including provider tests and series rename previews, map a 404
to `Error::NotFound` with the resource noun, id and Sonarr's response. Config singletons, bulk
methods and other query-filtered methods retain `Error::Api`; `is_not_found`
is true for both. Local validation returns `Error::InvalidInput` before the
request is sent; its `field` names the refused fields and its message never holds
a secret value. A provider create is refused this way when a field still holds
Sonarr's `********`. The `v5` feature's methods return
`Error::Unsupported` without sending their request when the server is older
than Sonarr v5. Configuration errors are `Error::Config` with a typed
`ConfigError` that never quotes a configured value.

Each variant shows its cause in its message or returns it from `source()`,
never both, so `{:#}` with `anyhow` prints each cause once.
`Error::public_message` gives text that is safe to log: no URL, response body or
decoder text. `Error::sonarr_message` gives what Sonarr said, for any variant that
holds an answer, and `Error::user_message` joins the two to show to a user. `Error::outcome_unknown` is true when Sonarr
may have acted on a request that failed, such as after a request timeout, a
5xx answer, a success that could not be decoded or a partial bulk delete; it
means nothing for a call that only reads. `Error` is non-exhaustive, so callers must allow
future variants.

A method's own `# Errors` section adds only what is specific to it.

## The `v5` feature

The off-by-default `v5` cargo feature adds the v5-only methods: the
`client.statistics()` handle (`get`, filtered by `StatisticsQuery`),
`history().for_season` and `history().for_episode`, `series().update_season`
(`PUT /api/v5/series/{id}/season`) and `releases().decisions`
(`GET /api/v5/release`, returning `models::v5::ReleaseResource` with Sonarr's
decision and typed `DownloadRejectionReason`s), and the `models::v5` module
of resources whose v5 schema differs from v3. Each method checks the server's
version through `system().server_info` first and returns
`Error::Unsupported`, sending nothing, when the server is older than Sonarr
v5. Every other method speaks v3 against every server, including Sonarr v5,
so v5 support is additive: there is no setting that switches the client to
v5. A raw request reaches any `/api/v5` path through its segments, with or
without the feature. The feature is off by default because `/api/v5` exists
only on Sonarr v5 servers.

## Commands

Sonarr runs searches, refreshes, renames and imports as queued commands.
`client.commands()` queues them (`run` with a `requests::CommandRequest`, or
a typed starter such as `series_search`) and returns the queued
`CommandResource`. `commands().wait(id, CommandWaitOptions)` polls the
command until it finishes: `completed` returns it, `failed` is
`Error::CommandFailed` with Sonarr's message, `aborted`,
`cancelled` and `orphaned` are `Error::CommandAborted`, and a command still
unfinished at the deadline is `Error::CommandTimedOut`.
`CommandWaitOptions::new(timeout, poll_interval)` refuses a poll interval
under 100 ms or longer than the timeout.

## Cancellation

Every method returns a future that does nothing until it is awaited, and
dropping it cancels the work on this side only. A request already sent may
still be acted on by Sonarr, so dropping the future of a method that writes
leaves the outcome unknown; each such method documents this under
"Cancel safety". Methods that send several requests, such as
`episode_files().bulk_delete` and `blocklist().clear`, can stop part-way.
Dropping `commands().wait` stops polling but leaves the command running; use
`commands().cancel` to stop it.

## Modules

- `client` provides `SonarrClient`, its builder, the handles, the raw
  `Request` and the handles' query types; `client::providers` holds the
  provider kinds and `client::settings` the config sections.
- `prelude` re-exports the client, its builder, `Error`, `Result`, the id
  types and `Paging` for a glob import.
- `config` loads client settings and documents their precedence; `env` reads
  the `SONARR_*` variables through the `Env` trait, so a test can pass a
  `MapEnv` instead of the process environment. Both need the `config`
  feature.
- `requests` validates shared request inputs.
- `models` contains the API request and response schemas; with the `v5`
  feature, `models::v5` holds the resources whose v5 schema differs from v3.
- `SecretString` and `ExposeSecret` are re-exported from `secrecy`.
- `error` defines the failures returned through `Result`.
- `testing`, with the `test-util` feature, provides the in-memory transport
  and error builders for tests.

## Secrets

The client returns every value as Sonarr sent it and never masks or changes one.
Sonarr itself sends `********` in place of a provider's `password` and `apiKey`
fields; other credentials, such as a key inside a release's download URL, arrive
as they are.

What the crate keeps out of logs is its own: the API key is a `SecretString` and
no `Debug` output shows it, tracing events carry the method, route, status and
elapsed time but no URL or body, and `Debug` leaves out the values of provider
fields, unknown members and most of a release, history record or host config.
Free text such as a command or log message is printed as Sonarr sent it, and a
`CommandRequest` prints its body, so do not log those. `Error::Api` quotes the
response body and `Error::CommandFailed` quotes Sonarr's message, so log an
error's `public_message()` rather than the error itself or its `user_message()`.

`backups().restore` and `backups().upload_restore` never restart Sonarr: they
return `restartRequired`, and the restored backup takes effect after
`system().restart`.

## Building a client without a config

The builder needs only a base URL and an API key:

```rust,no_run
use std::time::Duration;

use sonarr_core::models::SeriesId;
use sonarr_core::{SecretString, SonarrClient};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = SonarrClient::builder()
    .base_url("http://localhost:8989")
    .api_key(SecretString::from("0123456789abcdef0123456789abcdef"))
    .timeout(Duration::from_secs(10))
    .build()?;
let series = client.series().get(SeriesId::try_from(1)?).await?;
println!("{:?}", series.title);
# Ok(())
# }
```

## Raw requests

For an endpoint without a typed method, `request` sends any method to the
path its segments make, starting at the base URL, with the client's
authentication. A 429 reports the `Retry-After` header's wait, a 3xx is
`Error::Redirected` and is never followed, and any other status outside 2xx
is `Error::Api`:

```rust,no_run
use sonarr_core::models::TaskResource;
use sonarr_core::{Config, ConfigOverrides, Method, SonarrClient};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = SonarrClient::from_config(&Config::load(ConfigOverrides::default())?)?;
let tasks: Vec<TaskResource> = client
    .request(Method::GET, ["api", "v3", "system", "task"])
    .send()
    .await?;
println!("Sonarr has {} scheduled tasks", tasks.len());
# Ok(())
# }
```

`query` adds query pairs and `json` a JSON body. For a non-JSON success body
such as a media cover image, `send_bytes` returns the body as sent, as
`bytes::Bytes`, and `write_to` streams it into an `AsyncWrite`; both read
under the transfer timeout.

## Manual import

Downloads Sonarr could not import automatically go through list, then an
optional reprocess, then commit, then wait:

- `manual_import().list` lists the candidate files with the series, episodes,
  quality, languages, release group and rejections Sonarr detected.
- `manual_import().reprocess` re-evaluates edited items and returns them. It
  imports nothing.
- `manual_import().run` queues Sonarr's `ManualImport` command with a
  required `ImportMode` (`Move` relocates the source files) and returns the
  queued command. `ManualImportFile::from_item` maps a listed or reprocessed
  item to the file to import.
- The import is asynchronous, so wait for the command with
  `commands().wait`.

```rust,no_run
use sonarr_core::models::{ImportMode, ManualImportFile};
use sonarr_core::client::CommandWaitOptions;
use sonarr_core::client::ManualImportQuery;
use sonarr_core::{Config, ConfigOverrides, SonarrClient};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = SonarrClient::from_config(&Config::load(ConfigOverrides::default())?)?;

let candidates = client
    .manual_import().list(ManualImportQuery {
        download_id: Some("SABnzbd_nzo_abc123".to_string()),
        ..ManualImportQuery::default()
    })
    .await?;
let files = candidates
    .into_iter()
    .filter(|item| {
        item.rejections.as_ref().is_none_or(Vec::is_empty)
    })
    .map(|item| serde_json::to_value(item).and_then(ManualImportFile::from_item))
    .collect::<Result<Vec<_>, _>>()?;

let command = client.manual_import().run(files, ImportMode::Copy).await?;
if let Some(id) = command.id {
    let done = client.commands().wait(id, CommandWaitOptions::default()).await?;
    println!("{:?}", done.status);
}
# Ok(())
# }
```

## Where next

Start at [`SonarrClient`](https://docs.rs/sonarr-core/latest/sonarr_core/struct.SonarrClient.html):
each handle it returns lists its methods, and each method's `# Errors`
section adds what is specific to it to [Errors](#errors).

## License

[MIT](https://github.com/seferino-fernandez/sonarr-rs/blob/main/LICENSE)

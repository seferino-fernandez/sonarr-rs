//! Sonarr's queued commands, and waiting for one to finish.

use std::future::Future;
use std::time::Duration;

use serde::Serialize;

use super::{SonarrClient, resource_not_found};
use crate::redact::Secrets;
use crate::request_spec::spec;
use crate::requests::CommandRequest;
use crate::{Error, Result, models};

/// How [`Commands::wait`] polls a command: how often, and for how long in
/// all.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandWaitOptions {
    timeout: Duration,
    poll_interval: Duration,
}

impl CommandWaitOptions {
    /// The shortest poll interval, so a wait cannot flood Sonarr.
    pub const MIN_POLL_INTERVAL: Duration = Duration::from_millis(100);

    /// Waits at most `timeout`, checking the command every `poll_interval`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use sonarr_core::client::CommandWaitOptions;
    ///
    /// let options = CommandWaitOptions::new(Duration::from_secs(60), Duration::from_secs(1))?;
    /// assert_eq!(options.timeout(), Duration::from_secs(60));
    /// assert!(CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(2)).is_err());
    /// # Ok::<(), sonarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when `poll_interval` is shorter than
    /// [`MIN_POLL_INTERVAL`](Self::MIN_POLL_INTERVAL) or longer than
    /// `timeout`.
    pub fn new(timeout: Duration, poll_interval: Duration) -> Result<Self> {
        if poll_interval < Self::MIN_POLL_INTERVAL {
            return Err(Error::invalid_input(
                "poll_interval",
                "poll_interval must be at least 100 ms",
            ));
        }
        if poll_interval > timeout {
            return Err(Error::invalid_input(
                "poll_interval",
                "poll_interval must not be longer than timeout",
            ));
        }
        Ok(Self {
            timeout,
            poll_interval,
        })
    }

    /// The longest the whole wait may take.
    #[must_use]
    pub const fn timeout(self) -> Duration {
        self.timeout
    }

    /// The pause between two checks of the command.
    #[must_use]
    pub const fn poll_interval(self) -> Duration {
        self.poll_interval
    }
}

impl Default for CommandWaitOptions {
    /// Waits up to five minutes, checking every two seconds.
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(300),
            poll_interval: Duration::from_secs(2),
        }
    }
}

/// Commands, borrowed from [`SonarrClient::commands`].
#[derive(Clone, Copy, Debug)]
pub struct Commands<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Sonarr's commands: queue, inspect, cancel and wait for them.
    #[must_use]
    pub const fn commands(&self) -> Commands<'_> {
        Commands { client: self }
    }
}

impl Commands<'_> {
    /// Lists active and recently-completed commands.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<models::CommandResource>> {
        self.client.call(spec!(GET V3 "command")).await
    }

    /// Gets a single command by `id`; its `status` tells whether it has
    /// finished.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(&self, id: models::CommandId) -> Result<models::CommandResource> {
        self.client
            .call(spec!(GET V3 "command" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Command", &id))
    }

    /// Polls command `id` until it finishes, returning it once its status is
    /// `completed`.
    ///
    /// The timeout covers every request and pause from the start of this
    /// call. Statuses other than the finished ones, including ones this
    /// crate does not know, keep the wait going.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use serde_json::json;
    /// use sonarr_core::client::CommandWaitOptions;
    /// use sonarr_core::models::CommandId;
    /// use sonarr_core::testing::InMemory;
    /// use sonarr_core::{Method, SonarrClient};
    ///
    /// # #[tokio::main(flavor = "current_thread")]
    /// # async fn main() -> Result<(), sonarr_core::Error> {
    /// let memory = InMemory::new();
    /// let route = "/api/v3/command/{id}";
    /// memory.respond(Method::GET, route, 200, json!({"id": 9, "status": "started"}));
    /// memory.respond(Method::GET, route, 200, json!({"id": 9, "status": "completed"}));
    /// let client = SonarrClient::builder().in_memory(memory.clone()).build()?;
    ///
    /// let options = CommandWaitOptions::new(Duration::from_secs(5), Duration::from_millis(100))?;
    /// let command = client.commands().wait(CommandId::try_from(9)?, options).await?;
    /// assert_eq!(command.id, Some(CommandId::try_from(9)?));
    /// assert_eq!(memory.requests().len(), 2);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::CommandFailed`] with Sonarr's message, secrets
    /// masked, when the command failed; [`Error::CommandAborted`] when it was
    /// aborted, cancelled or orphaned; and [`Error::CommandTimedOut`] when
    /// it has not finished within `options.timeout()`. A failed poll returns
    /// its error, as listed under [errors](crate#errors), including
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future stops polling but does not cancel the command;
    /// use [`cancel`](Self::cancel) for that.
    pub async fn wait(
        &self,
        id: models::CommandId,
        options: CommandWaitOptions,
    ) -> Result<models::CommandResource> {
        poll_until_finished(id, options, self.client.secrets(), || self.get(id)).await
    }

    /// Cancels a queued/running command by `id`.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn cancel(&self, id: models::CommandId) -> Result<()> {
        self.client
            .send(spec!(DELETE V3 "command" {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Command", &id))
    }

    /// Queues `command` and returns it as Sonarr queued it. The command runs
    /// in the background; follow it with [`get`](Self::get) or
    /// [`wait`](Self::wait).
    ///
    /// Common commands and their fields (examples, not a closed set):
    ///
    /// - `Backup`
    /// - `CheckHealth`
    /// - `DownloadedEpisodesScan`: `path` (effectively required: Sonarr
    ///   accepts the command without it and then fails the run); optional
    ///   `downloadClientId`, `importMode` (`auto`, `move` or `copy`)
    /// - `RefreshMonitoredDownloads`
    /// - `ImportListSync`: optional `definitionId`
    /// - `RenameFiles`: `seriesId`, `files` (episode-file ids)
    /// - `ManualImport`: `files`, `importMode`; prefer the typed
    ///   [`ManualImport::run`](super::ManualImport::run)
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). An unknown command name is
    /// [`Error::Api`].
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn run(&self, command: CommandRequest) -> Result<models::CommandResource> {
        self.post(&command).await
    }

    /// Triggers a search for all monitored episodes of a series.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn series_search(
        &self,
        series_id: models::SeriesId,
    ) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({ "name": "SeriesSearch", "seriesId": series_id }))
            .await
    }

    /// Triggers a search for specific episodes.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn episode_search(
        &self,
        episode_ids: Vec<models::EpisodeId>,
    ) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({ "name": "EpisodeSearch", "episodeIds": episode_ids }))
            .await
    }

    /// Triggers a search for all monitored episodes of one season.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn season_search(
        &self,
        series_id: models::SeriesId,
        season_number: i32,
    ) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({
            "name": "SeasonSearch",
            "seriesId": series_id,
            "seasonNumber": season_number,
        }))
        .await
    }

    /// Triggers a search for all missing monitored episodes in the library.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn missing_search(&self) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({ "name": "MissingEpisodeSearch" }))
            .await
    }

    /// Triggers a search for all cutoff-unmet monitored episodes.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn cutoff_search(&self) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({ "name": "CutoffUnmetEpisodeSearch" }))
            .await
    }

    /// Refreshes series metadata. With `None`, refreshes every series.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn refresh_series(
        &self,
        series_id: Option<models::SeriesId>,
    ) -> Result<models::CommandResource> {
        let mut body = serde_json::json!({ "name": "RefreshSeries" });
        if let Some(id) = series_id
            && let Some(obj) = body.as_object_mut()
        {
            obj.insert("seriesId".to_owned(), serde_json::json!(id));
        }
        self.post(&body).await
    }

    /// Rescans series files from disk. With `None`, rescans every series.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn rescan_series(
        &self,
        series_id: Option<models::SeriesId>,
    ) -> Result<models::CommandResource> {
        let mut body = serde_json::json!({ "name": "RescanSeries" });
        if let Some(id) = series_id
            && let Some(obj) = body.as_object_mut()
        {
            obj.insert("seriesId".to_owned(), serde_json::json!(id));
        }
        self.post(&body).await
    }

    /// Triggers an immediate RSS sync across enabled indexers.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn rss_sync(&self) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({ "name": "RssSync" })).await
    }

    /// Renames the files of a series to match the naming config.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still queue the command.
    pub async fn rename_series(
        &self,
        series_id: models::SeriesId,
    ) -> Result<models::CommandResource> {
        self.post(&serde_json::json!({ "name": "RenameSeries", "seriesIds": [series_id] }))
            .await
    }

    /// POSTs a raw command JSON body to `/api/v3/command`.
    ///
    /// The `CommandResource` model cannot carry per-command fields
    /// (`seriesId`, `episodeIds`, ...), so command triggers send hand-built
    /// JSON here.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub(super) async fn post<B: Serialize + ?Sized>(
        &self,
        body: &B,
    ) -> Result<models::CommandResource> {
        self.client.call(spec!(POST V3 "command").json(body)?).await
    }
}

/// Calls `poll` every `options.poll_interval` until the command it reads
/// finishes, all within `options.timeout`.
async fn poll_until_finished<F, Fut>(
    id: models::CommandId,
    options: CommandWaitOptions,
    secrets: &Secrets,
    mut poll: F,
) -> Result<models::CommandResource>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<models::CommandResource>>,
{
    let polling = async {
        loop {
            if let Some(outcome) = outcome(id, poll().await?, secrets) {
                return outcome;
            }
            tokio::time::sleep(options.poll_interval).await;
        }
    };
    tokio::time::timeout(options.timeout, polling)
        .await
        .map_err(|_elapsed| Error::CommandTimedOut {
            command_id: id,
            timeout: options.timeout,
        })?
}

/// What a finished `command` means for [`Commands::wait`], or `None` while it
/// is still to run or running.
fn outcome(
    id: models::CommandId,
    command: models::CommandResource,
    secrets: &Secrets,
) -> Option<Result<models::CommandResource>> {
    use models::CommandStatus;
    match &command.status {
        Some(CommandStatus::Completed) => Some(Ok(command)),
        Some(CommandStatus::Failed) => {
            let message = command
                .message
                .as_deref()
                .or(command.exception.as_deref())
                .unwrap_or("Sonarr gave no reason");
            Some(Err(Error::CommandFailed {
                command_id: id,
                message: secrets.redact_text(message).into_owned(),
            }))
        }
        Some(
            status @ (CommandStatus::Aborted | CommandStatus::Cancelled | CommandStatus::Orphaned),
        ) => Some(Err(Error::CommandAborted {
            command_id: id,
            status: status.as_str().to_owned(),
        })),
        Some(CommandStatus::Queued | CommandStatus::Started | CommandStatus::Other(_)) | None => {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::time::Duration;

    use secrecy::SecretString;
    use tokio::time::Instant;

    use super::{CommandWaitOptions, poll_until_finished};
    use crate::models::{CommandId, CommandResource, CommandStatus};
    use crate::redact::Secrets;
    use crate::{Error, Result};

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    fn id() -> CommandId {
        CommandId::try_from(7).unwrap()
    }

    fn command(status: CommandStatus) -> CommandResource {
        CommandResource {
            id: Some(id()),
            status: Some(status),
            ..CommandResource::default()
        }
    }

    fn options(timeout_secs: u64, poll_secs: u64) -> CommandWaitOptions {
        CommandWaitOptions::new(
            Duration::from_secs(timeout_secs),
            Duration::from_secs(poll_secs),
        )
        .unwrap()
    }

    /// Waits on a command whose polls answer `script` in order, repeating
    /// its last entry; returns the outcome, the number of polls and the
    /// time the wait took on the paused clock.
    async fn wait_on(
        script: Vec<Result<CommandResource>>,
        options: CommandWaitOptions,
    ) -> (Result<CommandResource>, usize, Duration) {
        let mut script = VecDeque::from(script);
        let secrets = Secrets::new(SecretString::from(KEY));
        let mut polls = 0_usize;
        let started = Instant::now();
        let outcome = poll_until_finished(id(), options, &secrets, || {
            polls = polls.saturating_add(1);
            let next = if script.len() > 1 {
                script.pop_front().unwrap()
            } else {
                match script.front().unwrap() {
                    Ok(command) => Ok(command.clone()),
                    Err(_) => Err(Error::NotFound {
                        kind: "Command",
                        id: "7".to_owned(),
                    }),
                }
            };
            async move { next }
        })
        .await;
        (outcome, polls, started.elapsed())
    }

    #[tokio::test(start_paused = true)]
    async fn wait_returns_the_command_once_it_completes() {
        let (outcome, polls, elapsed) = wait_on(
            vec![
                Ok(command(CommandStatus::Queued)),
                Ok(command(CommandStatus::Started)),
                Ok(command(CommandStatus::Completed)),
            ],
            options(60, 2),
        )
        .await;
        assert_eq!(outcome.unwrap().status, Some(CommandStatus::Completed));
        assert_eq!(polls, 3);
        assert_eq!(elapsed, Duration::from_secs(4));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_command_is_command_failed_with_its_message_masked() {
        let failed = CommandResource {
            message: Some(format!("indexer rejected key {KEY}")),
            exception: Some("ignored while there is a message".to_owned()),
            ..command(CommandStatus::Failed)
        };
        let (outcome, polls, _) = wait_on(
            vec![Ok(command(CommandStatus::Started)), Ok(failed)],
            options(60, 1),
        )
        .await;
        let error = outcome.unwrap_err();
        assert!(
            matches!(&error, Error::CommandFailed { command_id, message }
                if *command_id == id() && message == "indexer rejected key ********"),
            "{error:?}"
        );
        assert_eq!(polls, 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_command_without_a_message_reports_its_exception_or_a_default() {
        let with_exception = CommandResource {
            exception: Some("disk full".to_owned()),
            ..command(CommandStatus::Failed)
        };
        let (outcome, _, _) = wait_on(vec![Ok(with_exception)], options(60, 1)).await;
        assert!(
            matches!(&outcome, Err(Error::CommandFailed { message, .. }) if message == "disk full"),
            "{outcome:?}"
        );
        let (bare, _, _) = wait_on(vec![Ok(command(CommandStatus::Failed))], options(60, 1)).await;
        assert!(
            matches!(&bare, Err(Error::CommandFailed { message, .. })
                if message == "Sonarr gave no reason"),
            "{bare:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn aborted_cancelled_and_orphaned_commands_are_command_aborted() {
        for (finished, wire) in [
            (CommandStatus::Aborted, "aborted"),
            (CommandStatus::Cancelled, "cancelled"),
            (CommandStatus::Orphaned, "orphaned"),
        ] {
            let (outcome, polls, _) = wait_on(
                vec![Ok(command(CommandStatus::Queued)), Ok(command(finished))],
                options(60, 1),
            )
            .await;
            assert!(
                matches!(&outcome, Err(Error::CommandAborted { command_id, status })
                    if *command_id == id() && status == wire),
                "{wire}: {outcome:?}"
            );
            assert_eq!(polls, 2);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_unfinished_command_times_out_at_the_deadline() {
        let (outcome, polls, elapsed) =
            wait_on(vec![Ok(command(CommandStatus::Started))], options(10, 3)).await;
        assert!(
            matches!(&outcome, Err(Error::CommandTimedOut { command_id, timeout })
                if *command_id == id() && *timeout == Duration::from_secs(10)),
            "{outcome:?}"
        );
        assert_eq!(polls, 4);
        assert_eq!(elapsed, Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn unknown_or_missing_statuses_keep_the_wait_going() {
        let (outcome, polls, _) = wait_on(
            vec![
                Ok(command(CommandStatus::Other("somethingNew".to_owned()))),
                Ok(CommandResource::default()),
                Ok(command(CommandStatus::Completed)),
            ],
            options(60, 1),
        )
        .await;
        outcome.unwrap();
        assert_eq!(polls, 3);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_poll_ends_the_wait_with_its_error() {
        let (outcome, polls, elapsed) = wait_on(
            vec![
                Ok(command(CommandStatus::Queued)),
                Err(Error::NotFound {
                    kind: "Command",
                    id: "7".to_owned(),
                }),
            ],
            options(60, 1),
        )
        .await;
        assert!(
            matches!(
                &outcome,
                Err(Error::NotFound {
                    kind: "Command",
                    ..
                })
            ),
            "{outcome:?}"
        );
        assert_eq!(polls, 2);
        assert_eq!(elapsed, Duration::from_secs(1));
    }
}

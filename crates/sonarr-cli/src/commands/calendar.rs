//! `sonarr calendar list`: upcoming/aired episodes between two dates.

use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::calendar;
use sonarr_core::SonarrClient;
use sonarr_core::client::CalendarQuery;
use sonarr_core::models::EpisodeResource;

use crate::output::{self, Outcome, OutputFormat, flag, flat, opt};
use crate::utils::filters::switch;
use crate::utils::paging::PageMeta;

/// `calendar` subcommands.
#[derive(clap::Subcommand)]
pub(crate) enum CalendarCommand {
    /// List the episodes airing in a date window.
    List(CalendarArgs),
}

/// Arguments for `calendar list`.
#[derive(clap::Args)]
pub(crate) struct CalendarArgs {
    /// Start date (ISO-8601, e.g. 2026-06-24).
    #[arg(long)]
    pub start: Option<String>,
    /// End date (ISO-8601).
    #[arg(long)]
    pub end: Option<String>,
    /// Include unmonitored episodes.
    #[arg(long)]
    pub unmonitored: bool,
    /// Restrict to series with this tag id or label (repeatable).
    #[arg(long, action = clap::ArgAction::Append)]
    pub tag: Vec<String>,
    #[command(flatten)]
    pub include: CalendarIncludes,
}

/// What `calendar list` embeds in each episode.
#[derive(clap::Args)]
pub(crate) struct CalendarIncludes {
    /// Embed each episode's series (`false` to leave it out).
    #[arg(id = "include_series", long = "include-series", value_name = "INCLUDE_SERIES", action = clap::ArgAction::Set, default_value_t = true)]
    pub series: bool,
    /// Embed each episode's file.
    #[arg(id = "include_episode_file", long = "include-episode-file")]
    pub episode_file: bool,
    /// Include episode images.
    #[arg(id = "include_episode_images", long = "include-episode-images")]
    pub episode_images: bool,
}

/// Converts a calendar date to its UTC-midnight instant.
fn midnight_utc(date: jiff::civil::Date) -> crate::error::Result<jiff::Timestamp> {
    date.to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .map_err(|_error| {
            crate::error::CliError::Usage(format!("date {date} is outside the supported range"))
        })
}

/// Computes the default calendar window: today through today + 7 days
/// (UTC midnights). Used only when the caller supplies neither bound.
fn default_window() -> crate::error::Result<(jiff::Timestamp, jiff::Timestamp)> {
    let today = jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date();
    let week_on = today
        .checked_add(jiff::Span::new().days(7))
        .unwrap_or(jiff::civil::Date::MAX);
    Ok((midnight_utc(today)?, midnight_utc(week_on)?))
}

/// Parses a user-supplied calendar bound: an RFC 3339 timestamp
/// (`2026-06-24T00:00:00Z`) or a plain `YYYY-MM-DD` date (UTC midnight).
fn parse_bound(raw: &str) -> crate::error::Result<jiff::Timestamp> {
    if let Ok(dt) = raw.parse::<jiff::Timestamp>() {
        return Ok(dt);
    }
    if let Ok(date) = jiff::civil::Date::strptime("%Y-%m-%d", raw) {
        return midnight_utc(date);
    }
    Err(crate::error::CliError::Usage(format!(
        "invalid date {raw:?}: expected YYYY-MM-DD or an RFC 3339 timestamp"
    )))
}

/// A calendar query with its date bounds already validated.
pub(crate) struct Request(CalendarQuery);

/// Parses date bounds before configuration is read.
pub(crate) fn prepare(args: &CalendarArgs) -> crate::error::Result<Request> {
    let (start, end) = match (args.start.as_deref(), args.end.as_deref()) {
        (None, None) => {
            let (s, e) = default_window()?;
            (Some(s), Some(e))
        }
        (s, e) => (
            s.map(parse_bound).transpose()?,
            e.map(parse_bound).transpose()?,
        ),
    };
    Ok(Request(CalendarQuery {
        start,
        end,
        unmonitored: Some(args.unmonitored),
        include_series: Some(args.include.series),
        include_episode_file: switch(args.include.episode_file),
        include_episode_images: switch(args.include.episode_images),
        tags: args.tag.clone(),
    }))
}

/// Runs a prepared `calendar` command.
pub(crate) async fn run(
    request: Request,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let episodes = calendar::List::call(client, request.0).await?;
    Ok(Outcome::list(move |format, out| {
        render(&episodes, format, out, "No episodes in this window.", None)
    }))
}

/// Emits a slice of episodes as the calendar table/json/csv. The calendar
/// command passes `page: None`; only tests pass `Some`, which adds a table
/// footer when rows are present. `wanted` uses its own paged renderer.
pub(crate) fn render(
    episodes: &[EpisodeResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
    empty_msg: &str,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    output::emit(
        &CalendarView {
            episodes,
            empty_msg,
        },
        output,
        page,
        out,
    )
}

pub(crate) struct CalendarView<'a> {
    pub(crate) episodes: &'a [EpisodeResource],
    pub(crate) empty_msg: &'a str,
}
impl output::Render for CalendarView<'_> {
    type Data = [EpisodeResource];
    fn data(&self) -> &Self::Data {
        self.episodes
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = [
            "Series ID",
            "Season",
            "Episode",
            "Title",
            "Air Date",
            "Has File",
            "Monitored",
        ];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let episodes = self.episodes;

        episodes
            .iter()
            .map(|e| {
                vec![
                    opt(e.series_id.as_ref()),
                    opt(e.season_number.as_ref()),
                    opt(e.episode_number.as_ref()),
                    flat(e.title.as_ref()),
                    flat(e.air_date.as_ref()),
                    flag(e.has_file.as_ref(), mode.is_table()),
                    flag(e.monitored.as_ref(), mode.is_table()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        let empty_msg = self.empty_msg;
        Some(empty_msg)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn calendar_repeats_tag_and_parses_include_series_false() {
        let cli = crate::cli::Cli::try_parse_from([
            "sonarr",
            "calendar",
            "list",
            "--tag",
            "1",
            "--tag",
            "anime",
            "--include-series",
            "false",
        ])
        .expect("parse calendar");
        let crate::cli::Command::Calendar {
            command: super::CalendarCommand::List(args),
        } = cli.command
        else {
            panic!("expected `calendar`");
        };
        assert_eq!(args.tag, ["1", "anime"]);
        assert!(!args.include.series);
        assert!(!args.include.episode_file);
        assert!(!args.include.episode_images);
    }

    #[test]
    fn calendar_include_series_defaults_to_true() {
        let cli = crate::cli::Cli::try_parse_from(["sonarr", "calendar", "list"])
            .expect("parse calendar");
        let crate::cli::Command::Calendar {
            command: super::CalendarCommand::List(args),
        } = cli.command
        else {
            panic!("expected `calendar`");
        };
        assert!(args.include.series);
        assert_eq!(args.tag, [] as [String; 0]);
    }
}

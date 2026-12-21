//! Episodes by air date.

use super::{Query, SonarrClient};
use crate::request_spec::spec;
use crate::{Result, models};

/// Range, filters and embeds for [`Calendar::list`].
///
/// Every field is optional and is sent only when set (an empty `Vec` is not
/// sent), so Sonarr's own defaults apply otherwise: every `include*` flag
/// defaults to `false` upstream.
#[derive(Clone, Debug, Default)]
pub struct CalendarQuery {
    /// Only episodes airing on or after this time (`start`, RFC 3339).
    pub start: Option<jiff::Timestamp>,
    /// Only episodes airing on or before this time (`end`, RFC 3339).
    pub end: Option<jiff::Timestamp>,
    /// Whether to include episodes from unmonitored series (`unmonitored`).
    pub unmonitored: Option<bool>,
    /// Whether to embed each episode's series (`includeSeries`).
    pub include_series: Option<bool>,
    /// Whether to embed each episode's file (`includeEpisodeFile`).
    pub include_episode_file: Option<bool>,
    /// Whether to include episode images (`includeEpisodeImages`).
    pub include_episode_images: Option<bool>,
    /// Tag ids or labels to restrict to series carrying them. Sent as one
    /// comma-joined `tags` value; Sonarr resolves each all-digit part as a tag
    /// id and anything else as a label.
    pub tags: Vec<String>,
}

impl CalendarQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self) -> Query {
        Query::default()
            .opt("start", self.start.map(rfc3339))
            .opt("end", self.end.map(rfc3339))
            .opt("unmonitored", self.unmonitored)
            .opt("includeSeries", self.include_series)
            .opt("includeEpisodeFile", self.include_episode_file)
            .opt("includeEpisodeImages", self.include_episode_images)
            .opt("tags", (!self.tags.is_empty()).then(|| self.tags.join(",")))
    }
}

/// An instant as RFC 3339 with a numeric `+00:00` offset.
fn rfc3339(value: jiff::Timestamp) -> String {
    value.display_with_offset(jiff::tz::Offset::UTC).to_string()
}

/// The calendar, borrowed from [`SonarrClient::calendar`].
#[derive(Clone, Copy, Debug)]
pub struct Calendar<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// The calendar of episodes by air date.
    #[must_use]
    pub const fn calendar(&self) -> Calendar<'_> {
        Calendar { client: self }
    }
}

impl Calendar<'_> {
    /// `GET /api/v3/calendar`: episodes airing between `query.start` and
    /// `query.end` (sent as RFC 3339 timestamps). Only the fields set in
    /// [`CalendarQuery`] are sent, so nothing is embedded unless asked for;
    /// `tags` goes out as one comma-joined value.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self, query: CalendarQuery) -> Result<Vec<models::EpisodeResource>> {
        self.client
            .call(spec!(GET V3 "calendar").query(&query.query().pairs()))
            .await
    }
}

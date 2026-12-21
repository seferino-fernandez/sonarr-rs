//! The download queue.

use super::{Query, SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::requests::Paging;
use crate::{Result, models};

/// Filters and embeds for [`Queue::list`].
///
/// Every field is optional and is sent only when set (an empty `Vec` is not
/// sent; a list is sent as one repeated key per value). Every `include*` flag
/// defaults to `false` upstream.
#[derive(Clone, Debug, Default)]
pub struct QueueQuery {
    /// Series ids to restrict to (`seriesIds`).
    pub series_ids: Vec<models::SeriesId>,
    /// Whether to include items Sonarr cannot match to a series
    /// (`includeUnknownSeriesItems`).
    pub include_unknown_series_items: Option<bool>,
    /// Whether to embed each item's series (`includeSeries`).
    pub include_series: Option<bool>,
    /// Whether to embed each item's episode (`includeEpisode`).
    pub include_episode: Option<bool>,
    /// Download protocol to restrict to (`protocol`).
    pub protocol: Option<models::DownloadProtocol>,
    /// Language ids to restrict to (`languages`). Plain integers: Sonarr's
    /// language and quality lists include `0` (unknown) and negative ids, which
    /// are valid filters.
    pub languages: Vec<i32>,
    /// Quality ids to restrict to (`quality`).
    pub quality: Vec<i32>,
    /// Queue statuses to restrict to (`status`).
    pub status: Vec<models::QueueStatus>,
}

impl QueueQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self, paging: &Paging) -> Result<Query> {
        Ok(paging
            .query()?
            .opt(
                "includeUnknownSeriesItems",
                self.include_unknown_series_items,
            )
            .opt("includeSeries", self.include_series)
            .opt("includeEpisode", self.include_episode)
            .many("seriesIds", &self.series_ids)
            .opt("protocol", self.protocol.as_ref())
            .many("languages", &self.languages)
            .many("quality", &self.quality)
            .many("status", &self.status))
    }
}

/// How [`Queue::delete`] and [`Queue::bulk_delete`] handle a removed
/// item's download.
#[derive(Clone, Copy, Debug)]
pub struct QueueRemoval {
    /// Whether to also delete the download from the download client.
    pub remove_from_client: Option<models::RemoveFromClient>,
    /// Whether to add the release to the blocklist.
    pub blocklist: models::Blocklist,
    /// Whether to skip the automatic search for a replacement.
    pub skip_redownload: models::SkipRedownload,
    /// Sent as `changeCategory` only when set. Sonarr acts on it only when
    /// `remove_from_client` is `No`: it then marks the download imported in
    /// the client instead of removing it.
    pub change_category: Option<bool>,
}

impl QueueRemoval {
    /// The removal as query pairs under their wire names.
    fn query(self) -> Query {
        Query::default()
            .opt(
                "removeFromClient",
                self.remove_from_client
                    .map(models::RemoveFromClient::is_yes),
            )
            .opt("blocklist", Some(self.blocklist.is_yes()))
            .opt("skipRedownload", Some(self.skip_redownload.is_yes()))
            .opt("changeCategory", self.change_category)
    }
}

/// The download queue, borrowed from [`SonarrClient::queue`].
#[derive(Clone, Copy, Debug)]
pub struct Queue<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// The download queue: list, grab and remove items.
    #[must_use]
    pub const fn queue(&self) -> Queue<'_> {
        Queue { client: self }
    }
}

impl Queue<'_> {
    /// `GET /api/v3/queue`: a page of the download queue. Only the fields set
    /// in [`QueueQuery`] are sent, so nothing is embedded unless asked for.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `paging` sets a page or page size of 0.
    pub async fn list(
        &self,
        paging: Paging,
        query: QueueQuery,
    ) -> Result<models::QueueResourcePagingResource> {
        self.client
            .call(spec!(GET V3 "queue").query(&query.query(&paging)?.pairs()))
            .await
    }

    /// Aggregate queue counts and error/warning flags.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn status(&self) -> Result<models::QueueStatusResource> {
        self.client.call(spec!(GET V3 "queue" "status")).await
    }

    /// Force-grabs a pending/delayed queue item by `id`.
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
    pub async fn grab(&self, id: models::QueueItemId) -> Result<()> {
        self.client
            .send(spec!(POST V3 "queue" "grab" {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Queue item", &id))
    }

    /// `POST /api/v3/queue/grab/bulk`: force-grab several queue items at once.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_grab(&self, ids: Vec<models::QueueItemId>) -> Result<()> {
        let resource = models::QueueBulkResource {
            ids: Some(ids),
            extra: models::UnknownFields::default(),
        };
        self.client
            .send(spec!(POST V3 "queue" "grab" "bulk").json(&resource)?)
            .await
            .map(drop)
    }

    /// Removes a queue item by `id`, handling the download as `removal`
    /// says.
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
    pub async fn delete(&self, id: models::QueueItemId, removal: QueueRemoval) -> Result<()> {
        let query = removal.query();
        self.client
            .send(spec!(DELETE V3 "queue" {id}).query(&query.pairs()))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Queue item", &id))
    }

    /// `DELETE /api/v3/queue/bulk`: remove several queue items at once,
    /// handling every download as `removal` says.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_delete(
        &self,
        ids: Vec<models::QueueItemId>,
        removal: QueueRemoval,
    ) -> Result<()> {
        let query = removal.query();
        let resource = models::QueueBulkResource {
            ids: Some(ids),
            extra: models::UnknownFields::default(),
        };
        self.client
            .send(
                spec!(DELETE V3 "queue" "bulk")
                    .query(&query.pairs())
                    .json(&resource)?,
            )
            .await
            .map(drop)
    }
}

//! Releases Sonarr will not grab again.

use super::{Query, SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::requests::Paging;
use crate::{Result, models};

/// Filters for [`Blocklist::list`].
///
/// Every field is optional and is sent only when non-empty, as one repeated
/// key per value.
#[derive(Clone, Debug, Default)]
pub struct BlocklistQuery {
    /// Series ids to restrict to (`seriesIds`).
    pub series_ids: Vec<models::SeriesId>,
    /// Download protocols to restrict to (`protocols`).
    pub protocols: Vec<models::DownloadProtocol>,
}

impl BlocklistQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self, paging: &Paging) -> Result<Query> {
        Ok(paging
            .query()?
            .many("seriesIds", &self.series_ids)
            .many("protocols", &self.protocols))
    }
}

/// The blocklist, borrowed from [`SonarrClient::blocklist`].
#[derive(Clone, Copy, Debug)]
pub struct Blocklist<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// The blocklist of releases Sonarr will not grab again.
    #[must_use]
    pub const fn blocklist(&self) -> Blocklist<'_> {
        Blocklist { client: self }
    }
}

impl Blocklist<'_> {
    /// `GET /api/v3/blocklist`: a page of the blocklist. Only the filters set
    /// in [`BlocklistQuery`] are sent.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `paging` sets a page or page size of 0.
    pub async fn list(
        &self,
        paging: Paging,
        query: BlocklistQuery,
    ) -> Result<models::BlocklistResourcePagingResource> {
        self.client
            .call(spec!(GET V3 "blocklist").query(&query.query(&paging)?.pairs()))
            .await
    }

    /// Removes a single blocklist entry by `id`.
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
    pub async fn delete(&self, id: models::BlocklistId) -> Result<()> {
        self.client
            .send(spec!(DELETE V3 "blocklist" {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, "Blocklist item", &id))
    }

    /// Clears the entire blocklist. Pages through every entry (Sonarr has no
    /// single "delete all" endpoint), then bulk-deletes the collected ids.
    /// Returns the number of entries removed.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// This sends more than one request. Dropping the future part-way can
    /// leave the earlier ones applied and the rest unsent.
    pub async fn clear(&self) -> Result<usize> {
        /// Page size used while collecting blocklist ids to clear.
        const PAGE_SIZE: u32 = 250;
        let mut ids = Vec::new();
        let mut page: u32 = 1;
        loop {
            let resource = self
                .list(
                    Paging {
                        page: Some(page),
                        page_size: Some(PAGE_SIZE),
                        ..Paging::default()
                    },
                    BlocklistQuery::default(),
                )
                .await?;
            let records = resource.records.unwrap_or_default();
            let fetched = records.len();
            ids.extend(records.into_iter().filter_map(|r| r.id));
            let total = usize::try_from(resource.total_records.unwrap_or(0)).unwrap_or(0);
            // Stop on a short/empty page (the last page), or once we've collected
            // every record the server reported. The short-page check is primary so
            // a missing `total_records` cannot end the loop prematurely.
            if fetched < usize::try_from(PAGE_SIZE).unwrap_or(usize::MAX)
                || (total > 0 && ids.len() >= total)
            {
                break;
            }
            page = page.saturating_add(1);
        }
        if ids.is_empty() {
            return Ok(0);
        }
        let count = ids.len();
        let resource = models::BlocklistBulkResource {
            ids: Some(ids),
            extra: models::UnknownFields::default(),
        };
        self.client
            .send(spec!(DELETE V3 "blocklist" "bulk").json(&resource)?)
            .await?;
        Ok(count)
    }
}

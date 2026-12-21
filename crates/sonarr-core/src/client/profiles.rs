//! Quality, delay and release profiles.

use super::{Query, Resources, SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::{Result, models};

impl SonarrClient {
    /// Quality profiles: the qualities and custom-format scores a series
    /// is downloaded at.
    #[must_use]
    pub const fn quality_profiles(&self) -> Resources<'_, models::QualityProfileResource> {
        Resources::new(self)
    }

    /// Delay profiles: how long to wait for a preferred protocol before
    /// grabbing a release.
    #[must_use]
    pub const fn delay_profiles(&self) -> Resources<'_, models::DelayProfileResource> {
        Resources::new(self)
    }

    /// Release profiles: required and ignored release terms.
    #[must_use]
    pub const fn release_profiles(&self) -> Resources<'_, models::ReleaseProfileResource> {
        Resources::new(self)
    }
}

impl Resources<'_, models::QualityProfileResource> {
    /// `GET /api/v3/qualityprofile/schema`: a server-built template profile
    /// to start a [`create`](Self::create) from.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn schema(&self) -> Result<models::QualityProfileResource> {
        self.client
            .call(spec!(GET V3 "qualityprofile" "schema"))
            .await
    }
}

impl Resources<'_, models::DelayProfileResource> {
    /// `PUT /api/v3/delayprofile/reorder/{id}`: moves a delay profile to be
    /// evaluated right after `after`, or first when `after` is `None`.
    /// Returns the reordered list.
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
    pub async fn reorder(
        &self,
        id: models::DelayProfileId,
        after: Option<models::DelayProfileId>,
    ) -> Result<Vec<models::DelayProfileResource>> {
        let query = Query::default().opt("after", after);
        self.client
            .call(spec!(PUT V3 "delayprofile" "reorder" {id}).query(&query.pairs()))
            .await
            .map_err(|error| resource_not_found(error, "Delay profile", &id))
    }
}

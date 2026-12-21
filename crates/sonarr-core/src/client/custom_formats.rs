//! Custom formats and auto tagging.

use super::{Resources, SonarrClient};
use crate::request_spec::spec;
use crate::{Error, Result, models};

impl SonarrClient {
    /// Custom formats: the release matchers that quality profiles score.
    #[must_use]
    pub const fn custom_formats(&self) -> Resources<'_, models::CustomFormatResource> {
        Resources::new(self)
    }

    /// Auto-tagging rules: tags Sonarr applies to series that match.
    #[must_use]
    pub const fn auto_tagging(&self) -> Resources<'_, models::AutoTaggingResource> {
        Resources::new(self)
    }
}

impl Resources<'_, models::CustomFormatResource> {
    /// `PUT /api/v3/customformat/bulk`: sets "include custom format when
    /// renaming" on many custom formats, returning the updated ones.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`] without
    /// sending a request when `ids` is empty, which Sonarr would answer with
    /// 400.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_edit(
        &self,
        ids: Vec<models::CustomFormatId>,
        include_custom_format_when_renaming: bool,
    ) -> Result<Vec<models::CustomFormatResource>> {
        if ids.is_empty() {
            return Err(Error::invalid_input(
                "ids",
                "custom format bulk edit needs at least one id",
            ));
        }
        let resource = models::CustomFormatBulkResource {
            ids: Some(ids),
            include_custom_format_when_renaming: Some(include_custom_format_when_renaming),
            ..models::CustomFormatBulkResource::default()
        };
        self.client
            .call(spec!(PUT V3 "customformat" "bulk").json(&resource)?)
            .await
    }

    /// `DELETE /api/v3/customformat/bulk`: deletes many custom formats by id.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`] without
    /// sending a request when `ids` is empty, which Sonarr would silently
    /// ignore.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_delete(&self, ids: Vec<models::CustomFormatId>) -> Result<()> {
        if ids.is_empty() {
            return Err(Error::invalid_input(
                "ids",
                "custom format bulk delete needs at least one id",
            ));
        }
        let resource = models::CustomFormatBulkResource {
            ids: Some(ids),
            ..models::CustomFormatBulkResource::default()
        };
        self.client
            .send(spec!(DELETE V3 "customformat" "bulk").json(&resource)?)
            .await
            .map(drop)
    }

    /// `GET /api/v3/customformat/schema`: the available custom-format
    /// specification implementations (release title, source, resolution,
    /// language, size, ...).
    ///
    /// Returns untyped JSON, a JSON array of specification templates,
    /// because the API description pins no schema for this endpoint.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn schema(&self) -> Result<serde_json::Value> {
        self.client
            .call(spec!(GET V3 "customformat" "schema"))
            .await
    }
}

impl Resources<'_, models::AutoTaggingResource> {
    /// `GET /api/v3/autotagging/schema`: the available auto-tagging
    /// specification implementations. Fields this crate does not type are
    /// kept in each schema's and field's `extra`.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn schema(&self) -> Result<Vec<models::AutoTaggingSpecificationSchema>> {
        self.client.call(spec!(GET V3 "autotagging" "schema")).await
    }
}

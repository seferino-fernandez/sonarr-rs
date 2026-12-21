//! Quality definitions: the size limits of each quality.

use super::{SonarrClient, require_id, resource_not_found};
use crate::request_spec::spec;
use crate::{Result, models};

/// Quality definitions, borrowed from [`SonarrClient::quality_definitions`].
///
/// Definitions are a fixed set, one per quality, so there is no create or
/// delete.
#[derive(Clone, Copy, Debug)]
pub struct QualityDefinitions<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Quality definitions: each quality's title and size limits.
    #[must_use]
    pub const fn quality_definitions(&self) -> QualityDefinitions<'_> {
        QualityDefinitions { client: self }
    }
}

impl QualityDefinitions<'_> {
    /// `GET /api/v3/qualitydefinition`: every quality definition.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<models::QualityDefinitionResource>> {
        self.client.call(spec!(GET V3 "qualitydefinition")).await
    }

    /// `GET /api/v3/qualitydefinition/{id}`: one quality definition.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(
        &self,
        id: models::QualityDefinitionId,
    ) -> Result<models::QualityDefinitionResource> {
        self.client
            .call(spec!(GET V3 "qualitydefinition" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Quality definition", &id))
    }

    /// `PUT /api/v3/qualitydefinition/{id}`: replaces the definition whose id
    /// `definition` carries, returning the server's updated definition.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `definition` has no id, and
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn update(
        &self,
        definition: models::QualityDefinitionResource,
    ) -> Result<models::QualityDefinitionResource> {
        let id = require_id(definition.id, "quality definition")?;
        self.client
            .call(spec!(PUT V3 "qualitydefinition" {id}).json(&definition)?)
            .await
            .map_err(|error| resource_not_found(error, "Quality definition", &id))
    }

    /// `PUT /api/v3/qualitydefinition/update`: replaces many definitions at
    /// once, as the Sonarr UI saves them. Returns every definition after the
    /// update, not only the ones sent; an empty response body is an empty
    /// list.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_update(
        &self,
        definitions: Vec<models::QualityDefinitionResource>,
    ) -> Result<Vec<models::QualityDefinitionResource>> {
        self.client
            .call::<Option<Vec<_>>>(spec!(PUT V3 "qualitydefinition" "update").json(&definitions)?)
            .await
            .map(Option::unwrap_or_default)
    }

    /// `GET /api/v3/qualitydefinition/limits`: the smallest and largest
    /// sizes Sonarr accepts in a definition.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn limits(&self) -> Result<models::QualityDefinitionLimitsResource> {
        self.client
            .call(spec!(GET V3 "qualitydefinition" "limits"))
            .await
    }
}

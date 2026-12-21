//! Tags, root folders, remote path mappings and import-list exclusions.

use super::{Resources, SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::requests::Paging;
use crate::{Result, models};

impl SonarrClient {
    /// Tags, and the resources that reference each.
    #[must_use]
    pub const fn tags(&self) -> Resources<'_, models::TagResource> {
        Resources::new(self)
    }

    /// Root folders: the folders series are stored under. A root folder
    /// cannot be updated, only added and removed.
    #[must_use]
    pub const fn root_folders(&self) -> Resources<'_, models::RootFolderResource> {
        Resources::new(self)
    }

    /// Remote path mappings: how a download client's paths map to Sonarr's.
    #[must_use]
    pub const fn remote_path_mappings(&self) -> Resources<'_, models::RemotePathMappingResource> {
        Resources::new(self)
    }

    /// Import-list exclusions: series import lists must not add again.
    #[must_use]
    pub const fn import_list_exclusions(
        &self,
    ) -> Resources<'_, models::ImportListExclusionResource> {
        Resources::new(self)
    }
}

impl Resources<'_, models::TagResource> {
    /// `GET /api/v3/tag/detail`: every tag with the resources that reference
    /// it.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn details(&self) -> Result<Vec<models::TagDetailsResource>> {
        self.client.call(spec!(GET V3 "tag" "detail")).await
    }

    /// `GET /api/v3/tag/detail/{id}`: one tag with the resources that
    /// reference it.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn detail(&self, id: models::TagId) -> Result<models::TagDetailsResource> {
        self.client
            .call(spec!(GET V3 "tag" "detail" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Tag", &id))
    }
}

impl Resources<'_, models::ImportListExclusionResource> {
    /// `GET /api/v3/importlistexclusion/paged`: one page of exclusions.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `paging` sets a page or page size of 0.
    pub async fn paged(
        &self,
        paging: Paging,
    ) -> Result<models::ImportListExclusionResourcePagingResource> {
        self.client
            .call(spec!(GET V3 "importlistexclusion" "paged").query(&paging.query()?.pairs()))
            .await
    }

    /// `DELETE /api/v3/importlistexclusion/bulk`: deletes many exclusions by
    /// id.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn bulk_delete(&self, ids: Vec<models::ImportListExclusionId>) -> Result<()> {
        let resource = models::ImportListExclusionBulkResource {
            ids: Some(ids),
            extra: models::UnknownFields::default(),
        };
        self.client
            .send(spec!(DELETE V3 "importlistexclusion" "bulk").json(&resource)?)
            .await
            .map(drop)
    }
}

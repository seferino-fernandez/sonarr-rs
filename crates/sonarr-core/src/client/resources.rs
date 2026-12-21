//! One generic handle for every plain create-read-update-delete resource.
//!
//! [`Resources`] writes `list`, `get`, `create`, `update` and `delete` once
//! for any [`Resource`]. Verbs only one resource has, such as
//! [`reorder`](Resources::reorder) for delay profiles, are inherent methods on
//! that resource's handle.

use std::fmt;
use std::marker::PhantomData;

use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{SonarrClient, require_id, resource_not_found};
use crate::request_spec::{RequestSpec, route};
use crate::transport::ApiBase;
use crate::{Result, models};

mod sealed {
    /// The route templates a resource's requests are labelled with.
    pub struct Routes {
        pub list: &'static str,
        pub get: &'static str,
        pub create: &'static str,
        pub update: &'static str,
        pub delete: &'static str,
    }

    /// Seals [`super::Resource`] and carries what the generic verbs need
    /// but callers do not.
    pub trait Sealed {
        /// The segment after `/api/v3/`, such as `tag`.
        const PATH: &'static str;
        /// The capitalised name [`crate::Error::NotFound`] carries.
        const TITLE: &'static str;
        /// The lowercase name a refused update names.
        const NOUN: &'static str;
        const ROUTES: Routes;
    }
}

/// A resource served by the generic [`Resources`] handle.
///
/// The trait is sealed: the quality, delay and release profiles, root
/// folders, tags, remote path mappings, custom formats, auto-tagging rules
/// and import-list exclusions implement it.
pub trait Resource: sealed::Sealed + Serialize + DeserializeOwned + Send + Sync {
    /// The resource's id type.
    type Id: Copy + fmt::Display + Send + Sync;

    /// The resource's id, absent on one not yet created.
    fn id(&self) -> Option<Self::Id>;
}

/// A [`Resource`] Sonarr can replace in place. Root folders cannot be.
pub trait UpdatableResource: Resource {}

macro_rules! resource {
    (@updatable $resource:ty) => {
        impl UpdatableResource for $resource {}
    };
    ($resource:ty, $id:ty, $path:literal, $title:literal, $noun:literal $(, $updatable:ident)?) => {
        impl sealed::Sealed for $resource {
            const PATH: &'static str = $path;
            const TITLE: &'static str = $title;
            const NOUN: &'static str = $noun;
            const ROUTES: sealed::Routes = sealed::Routes {
                list: route!(GET V3 $path),
                get: route!(GET V3 $path {id}),
                create: route!(POST V3 $path),
                update: route!(PUT V3 $path {id}),
                delete: route!(DELETE V3 $path {id}),
            };
        }

        impl Resource for $resource {
            type Id = $id;

            fn id(&self) -> Option<$id> {
                self.id
            }
        }

        $(resource!(@$updatable $resource);)?
    };
}

resource!(
    models::QualityProfileResource,
    models::QualityProfileId,
    "qualityprofile",
    "Quality profile",
    "quality profile",
    updatable
);
resource!(
    models::DelayProfileResource,
    models::DelayProfileId,
    "delayprofile",
    "Delay profile",
    "delay profile",
    updatable
);
resource!(
    models::ReleaseProfileResource,
    models::ReleaseProfileId,
    "releaseprofile",
    "Release profile",
    "release profile",
    updatable
);
resource!(
    models::RootFolderResource,
    models::RootFolderId,
    "rootfolder",
    "Root folder",
    "root folder"
);
resource!(
    models::TagResource,
    models::TagId,
    "tag",
    "Tag",
    "tag",
    updatable
);
resource!(
    models::RemotePathMappingResource,
    models::RemotePathMappingId,
    "remotepathmapping",
    "Remote path mapping",
    "remote path mapping",
    updatable
);
resource!(
    models::CustomFormatResource,
    models::CustomFormatId,
    "customformat",
    "Custom format",
    "custom format",
    updatable
);
resource!(
    models::AutoTaggingResource,
    models::AutoTaggingId,
    "autotagging",
    "Auto tagging",
    "auto tagging",
    updatable
);
resource!(
    models::ImportListExclusionResource,
    models::ImportListExclusionId,
    "importlistexclusion",
    "Exclusion",
    "exclusion",
    updatable
);

/// List, get, create, update and delete for resource `R`, borrowed from an
/// accessor such as [`SonarrClient::tags`].
///
/// Every route starts with `/api/v3/{path}`, where `{path}` is the resource's
/// segment, such as `tag`.
pub struct Resources<'a, R> {
    pub(super) client: &'a SonarrClient,
    resource: PhantomData<fn() -> R>,
}

impl<R> Clone for Resources<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Resources<'_, R> {}

impl<R> fmt::Debug for Resources<'_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resources")
            .field("resource", &std::any::type_name::<R>())
            .field("client", self.client)
            .finish()
    }
}

impl<'a, R> Resources<'a, R> {
    pub(super) const fn new(client: &'a SonarrClient) -> Self {
        Self {
            client,
            resource: PhantomData,
        }
    }
}

impl<R: Resource> Resources<'_, R> {
    /// `GET /api/v3/{path}`: every resource of this kind.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<R>> {
        self.client
            .call(RequestSpec::new(
                R::ROUTES.list,
                Method::GET,
                ApiBase::V3,
                vec![R::PATH.to_owned()],
            ))
            .await
    }

    /// `GET /api/v3/{path}/{id}`: one resource by id.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(&self, id: R::Id) -> Result<R> {
        self.client
            .call(RequestSpec::new(
                R::ROUTES.get,
                Method::GET,
                ApiBase::V3,
                vec![R::PATH.to_owned(), id.to_string()],
            ))
            .await
            .map_err(|error| resource_not_found(error, R::TITLE, &id))
    }

    /// `POST /api/v3/{path}`: creates `resource`, returning it with its
    /// server-assigned id. The body should carry no id.
    ///
    /// # Examples
    ///
    /// ```
    /// use serde_json::json;
    /// use sonarr_core::models::{TagId, TagResource};
    /// use sonarr_core::testing::{InMemory, RecordedBody};
    /// use sonarr_core::{Method, SonarrClient};
    ///
    /// # #[tokio::main(flavor = "current_thread")]
    /// # async fn main() -> Result<(), sonarr_core::Error> {
    /// let memory = InMemory::new();
    /// memory.respond(Method::POST, "/api/v3/tag", 201, json!({"id": 3, "label": "anime"}));
    /// let client = SonarrClient::builder().in_memory(memory.clone()).build()?;
    ///
    /// let tag = TagResource {
    ///     label: Some("anime".to_owned()),
    ///     ..TagResource::default()
    /// };
    /// let created = client.tags().create(tag).await?;
    /// assert_eq!(created.id, Some(TagId::try_from(3)?));
    ///
    /// let [request] = memory.requests().try_into().expect("one request");
    /// assert_eq!(request.body, RecordedBody::Json(json!({"label": "anime"})));
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn create(&self, resource: R) -> Result<R> {
        self.client
            .call(
                RequestSpec::new(
                    R::ROUTES.create,
                    Method::POST,
                    ApiBase::V3,
                    vec![R::PATH.to_owned()],
                )
                .json(&resource)?,
            )
            .await
    }

    /// `DELETE /api/v3/{path}/{id}`: deletes one resource by id.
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
    pub async fn delete(&self, id: R::Id) -> Result<()> {
        self.client
            .send(RequestSpec::new(
                R::ROUTES.delete,
                Method::DELETE,
                ApiBase::V3,
                vec![R::PATH.to_owned(), id.to_string()],
            ))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, R::TITLE, &id))
    }
}

impl<R: UpdatableResource> Resources<'_, R> {
    /// `PUT /api/v3/{path}/{id}`: replaces the resource whose id `resource`
    /// carries, returning the server's updated resource.
    ///
    /// # Examples
    ///
    /// ```
    /// use serde_json::json;
    /// use sonarr_core::models::{TagId, TagResource};
    /// use sonarr_core::testing::InMemory;
    /// use sonarr_core::{Method, SonarrClient};
    ///
    /// # #[tokio::main(flavor = "current_thread")]
    /// # async fn main() -> Result<(), sonarr_core::Error> {
    /// let memory = InMemory::new();
    /// memory.respond(Method::GET, "/api/v3/tag/{id}", 200, json!({"id": 3, "label": "anime"}));
    /// memory.respond(Method::PUT, "/api/v3/tag/{id}", 202, json!({"id": 3, "label": "animation"}));
    /// let client = SonarrClient::builder().in_memory(memory.clone()).build()?;
    ///
    /// let mut tag = client.tags().get(TagId::try_from(3)?).await?;
    /// tag.label = Some("animation".to_owned());
    /// let updated = client.tags().update(tag).await?;
    /// assert_eq!(updated.label.as_deref(), Some("animation"));
    /// assert_eq!(memory.requests()[1].path, "/api/v3/tag/3");
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) without sending a
    /// request when `resource` has no id, and
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn update(&self, resource: R) -> Result<R> {
        let id = require_id(resource.id(), R::NOUN)?;
        self.client
            .call(
                RequestSpec::new(
                    R::ROUTES.update,
                    Method::PUT,
                    ApiBase::V3,
                    vec![R::PATH.to_owned(), id.to_string()],
                )
                .json(&resource)?,
            )
            .await
            .map_err(|error| resource_not_found(error, R::TITLE, &id))
    }
}

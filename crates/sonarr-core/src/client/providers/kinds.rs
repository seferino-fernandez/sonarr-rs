//! The provider kinds, their wire resources and their id types.

use std::fmt::{self, Debug};

use serde::{Serialize, de::DeserializeOwned};

use crate::{Error, models, requests};

mod sealed {
    pub trait Sealed {}
}

/// Shared typed access to a provider's unchanged wire resource. This trait is sealed.
pub trait ProviderResource:
    sealed::Sealed + Serialize + DeserializeOwned + Clone + Debug + Send + Sync + 'static
{
    /// The provider kind's id type.
    type Id: ProviderId;
    /// The provider's database id.
    fn id(&self) -> Option<Self::Id>;
    /// Sets or clears the provider's database id.
    fn set_id(&mut self, id: Option<Self::Id>);
    /// The display name, if present.
    fn name(&self) -> Option<&str>;
    /// Configuration fields, empty when absent or null.
    fn fields(&self) -> &[models::Field];
    /// Mutable configuration fields, when present and non-null.
    fn fields_mut(&mut self) -> Option<&mut Vec<models::Field>>;
    /// The implementation type, if present.
    fn implementation(&self) -> Option<&str>;
    /// The settings contract, if present.
    fn config_contract(&self) -> Option<&str>;
    /// Unknown top-level wire keys preserved on round trips.
    fn extra(&self) -> &models::UnknownFields;
}

macro_rules! provider_resource {
    ($($resource:ty => $id:ty),+ $(,)?) => {$(
        impl sealed::Sealed for $resource {}
        impl ProviderResource for $resource {
            type Id = $id;
            fn id(&self) -> Option<$id> { self.id }
            fn set_id(&mut self, id: Option<$id>) { self.id = id; }
            fn name(&self) -> Option<&str> { self.name.as_deref() }
            fn fields(&self) -> &[models::Field] { self.fields.as_deref().unwrap_or_default() }
            fn fields_mut(&mut self) -> Option<&mut Vec<models::Field>> { self.fields.as_mut() }
            fn implementation(&self) -> Option<&str> { self.implementation.as_deref() }
            fn config_contract(&self) -> Option<&str> { self.config_contract.as_deref() }
            fn extra(&self) -> &models::UnknownFields { &self.extra }
        }
    )+};
}
provider_resource!(
    models::IndexerResource => models::IndexerId,
    models::DownloadClientResource => models::DownloadClientId,
    models::NotificationResource => models::NotificationId,
    models::ImportListResource => models::ImportListId,
    models::MetadataResource => models::MetadataId,
);

/// The id types of the provider kinds. This trait is sealed.
pub trait ProviderId:
    sealed::Sealed
    + Copy
    + Debug
    + fmt::Display
    + Eq
    + std::hash::Hash
    + Into<i32>
    + TryFrom<i32, Error = Error>
    + Serialize
    + DeserializeOwned
    + Send
    + Sync
    + 'static
{
}
macro_rules! provider_id {
    ($($id:ty),+ $(,)?) => {$(
        impl sealed::Sealed for $id {}
        impl ProviderId for $id {}
    )+};
}
provider_id!(
    models::IndexerId,
    models::DownloadClientId,
    models::NotificationId,
    models::ImportListId,
    models::MetadataId,
);

/// A supported provider endpoint and its resource type. This trait is sealed.
pub trait ProviderKind: sealed::Sealed {
    /// The API path segment.
    const PATH: &'static str;
    /// The lowercase noun used in request validation and refusal messages.
    const NOUN: &'static str;
    /// The resource title used by [`Error::NotFound`].
    const TITLE: &'static str;
    /// The id type of this kind's providers.
    type Id: ProviderId;
    /// The existing typed wire resource for this kind.
    type Resource: ProviderResource<Id = Self::Id>;
}

macro_rules! provider_kind {
    ($kind:ident, $path:literal, $noun:literal, $title:literal, $resource:ty, $id:ty) => {
        #[doc = concat!($title, " provider kind.")]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $kind {}
        impl sealed::Sealed for $kind {}
        impl ProviderKind for $kind {
            const PATH: &'static str = $path;
            const NOUN: &'static str = $noun;
            const TITLE: &'static str = $title;
            type Id = $id;
            type Resource = $resource;
        }
    };
}
provider_kind!(
    Indexer,
    "indexer",
    "indexer",
    "Indexer",
    models::IndexerResource,
    models::IndexerId
);
provider_kind!(
    DownloadClient,
    "downloadclient",
    "download client",
    "Download client",
    models::DownloadClientResource,
    models::DownloadClientId
);
provider_kind!(
    Notification,
    "notification",
    "notification",
    "Notification",
    models::NotificationResource,
    models::NotificationId
);
provider_kind!(
    ImportList,
    "importlist",
    "import list",
    "Import list",
    models::ImportListResource,
    models::ImportListId
);
provider_kind!(
    Metadata,
    "metadata",
    "metadata",
    "Metadata",
    models::MetadataResource,
    models::MetadataId
);

/// Provider kinds that support bulk edits and deletion.
///
/// ```no_run
/// use sonarr_core::{SonarrClient, Result};
/// use sonarr_core::client::providers::*;
/// use sonarr_core::requests::{Ids, ProviderBulkEdit};
/// use sonarr_core::models::{IndexerBulkResource, IndexerId};
/// async fn bulk(client: &SonarrClient) -> Result<()> {
///     let edit = ProviderBulkEdit::<Indexer>::new(
///         Ids::new("ids", vec![IndexerId::try_from(1)?])?, None,
///         IndexerBulkResource { priority: Some(10), ..Default::default() },
///     )?;
///     client.providers::<Indexer>().bulk_edit(edit).await?;
///     client.providers::<Indexer>().bulk_delete(vec![IndexerId::try_from(1)?]).await?;
///     Ok(())
/// }
/// ```
///
/// ```compile_fail
/// use sonarr_core::{SonarrClient, Result};
/// use sonarr_core::client::providers::*;
/// use sonarr_core::requests::{Ids, ProviderBulkEdit};
/// use sonarr_core::models::{IndexerBulkResource, IndexerId};
/// async fn bulk(client: &SonarrClient) -> Result<()> {
///     let edit = ProviderBulkEdit::<Indexer>::new(
///         Ids::new("ids", vec![IndexerId::try_from(1)?])?, None,
///         IndexerBulkResource { priority: Some(10), ..Default::default() },
///     )?;
///     client.providers::<Metadata>().bulk_edit(edit).await?;
///     client.providers::<Metadata>().bulk_delete(vec![IndexerId::try_from(1)?]).await?;
///     Ok(())
/// }
/// ```
///
/// ```compile_fail
/// use sonarr_core::{SonarrClient, Result};
/// use sonarr_core::client::providers::*;
/// use sonarr_core::requests::{Ids, ProviderBulkEdit};
/// use sonarr_core::models::{IndexerBulkResource, IndexerId};
/// async fn bulk(client: &SonarrClient) -> Result<()> {
///     let edit = ProviderBulkEdit::<Indexer>::new(
///         Ids::new("ids", vec![IndexerId::try_from(1)?])?, None,
///         IndexerBulkResource { priority: Some(10), ..Default::default() },
///     )?;
///     client.providers::<Notification>().bulk_edit(edit).await?;
///     client.providers::<Notification>().bulk_delete(vec![IndexerId::try_from(1)?]).await?;
///     Ok(())
/// }
/// ```
pub trait BulkProviderKind: ProviderKind {
    /// The kind's validated bulk-edit fields.
    type BulkEdit: requests::ProviderFields<Id = Self::Id>;
}
impl BulkProviderKind for Indexer {
    type BulkEdit = models::IndexerBulkResource;
}
impl BulkProviderKind for DownloadClient {
    type BulkEdit = models::DownloadClientBulkResource;
}
impl BulkProviderKind for ImportList {
    type BulkEdit = models::ImportListBulkResource;
}

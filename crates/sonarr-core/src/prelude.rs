//! The names most programs using this crate need, for a glob import.
//!
//! ```no_run
//! use sonarr_core::prelude::*;
//!
//! # async fn run() -> Result<()> {
//! let client = SonarrClient::builder()
//!     .base_url("http://localhost:8989")
//!     .api_key("0123456789abcdef0123456789abcdef".into())
//!     .build()?;
//! for tag in client.tags().list().await? {
//!     println!("{:?}", tag.label);
//! }
//! # Ok(())
//! # }
//! ```

pub use crate::models::{
    AutoTaggingId, BackupId, BlocklistId, CommandId, CustomFormatId, DelayProfileId,
    DownloadClientId, EpisodeFileId, EpisodeId, HistoryId, ImportListExclusionId, ImportListId,
    IndexerId, LanguageProfileId, MetadataId, NotificationId, QualityDefinitionId,
    QualityProfileId, QueueItemId, ReleaseProfileId, RemotePathMappingId, RootFolderId, SeriesId,
    TagId, TaskId, TvdbId,
};
pub use crate::requests::Paging;
pub use crate::{Error, Result, SonarrClient, SonarrClientBuilder};

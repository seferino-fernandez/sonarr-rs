//! The authenticated Sonarr client and the handles that group its
//! operations.
//!
//! [`SonarrClient`] sends authenticated requests, maps endpoint failures into
//! [`Error`], and is cheap to clone. Each handle, such as
//! [`Series`](crate::client::Series) from [`SonarrClient::series`], borrows
//! the client and names its methods by verb. Plain create-read-update-delete
//! resources, such as tags, share the generic
//! [`Resources`](crate::client::Resources) handle. Provider kinds are in
//! [`providers`](crate::client::providers) and config sections in
//! [`settings`](crate::client::settings). [`SonarrClient::request`] builds a
//! raw [`Request`](crate::client::Request) for an endpoint without a typed
//! method.

mod assertions;
mod backups;
mod blocklist;
mod builder;
mod calendar;
mod commands;
mod custom_formats;
mod episode_files;
mod episodes;
mod history;
mod library_settings;
mod logs;
mod manual_import;
mod profiles;
pub mod providers;
mod quality_definitions;
mod query;
mod queue;
mod reference_lists;
mod releases;
mod request;
mod resources;
mod series;
pub mod settings;
mod sonarr_client;
#[cfg(feature = "v5")]
mod statistics;
mod support;
mod system;
mod wanted;

pub use backups::Backups;
pub use blocklist::{Blocklist, BlocklistQuery};
pub use builder::SonarrClientBuilder;
#[cfg(feature = "config")]
pub(crate) use builder::{DEFAULT_TIMEOUT, DEFAULT_TRANSFER_TIMEOUT};
pub use calendar::{Calendar, CalendarQuery};
pub use commands::{CommandWaitOptions, Commands};
pub use episode_files::{EpisodeFileQuery, EpisodeFiles};
pub use episodes::{EpisodeQuery, Episodes};
pub use history::{History, HistoryFilter, HistoryQuery};
pub use logs::{LogFileDownload, Logs};
pub use manual_import::{ManualImport, ManualImportQuery};
pub use quality_definitions::QualityDefinitions;
pub(crate) use query::Query;
pub use queue::{Queue, QueueQuery, QueueRemoval};
pub use reference_lists::{IndexerFlags, LanguageProfiles, Languages};
pub use releases::Releases;
pub use request::Request;
pub use resources::{Resource, Resources, UpdatableResource};
pub use series::Series;
pub use sonarr_client::SonarrClient;
#[cfg(feature = "v5")]
pub use statistics::{Statistics, StatisticsQuery};
pub(crate) use support::{reject_masked_fields, require_id, resource_not_found};
pub use system::System;
pub use wanted::{Wanted, WantedCutoffQuery, WantedMissingQuery};

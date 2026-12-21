//! The Sonarr v5 resources whose schema differs from v3, for the methods the
//! off-by-default `v5` feature adds.
//!
//! Resources whose v5 schema matches v3 are not duplicated here; the ones the
//! v5 models use are re-exported below.

mod download_rejection_reason;
pub use self::download_rejection_reason::DownloadRejectionReason;
mod download_rejection_resource;
pub use self::download_rejection_resource::DownloadRejectionResource;
mod release_decision_resource;
pub use self::release_decision_resource::ReleaseDecisionResource;
mod release_history_resource;
pub use self::release_history_resource::ReleaseHistoryResource;
mod release_info_resource;
pub use self::release_info_resource::ReleaseInfoResource;
mod release_resource;
pub use self::release_resource::ReleaseResource;

// Identical in v3 and v5, so the v3 models serve both.
pub use super::{
    AlternateTitleResource, CustomFormatResource, DownloadProtocol, Language, QualityModel,
    RejectionType, ReleaseEpisodeResource,
};

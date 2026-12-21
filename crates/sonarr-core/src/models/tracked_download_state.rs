//! Where a tracked download is in the import pipeline.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Where a tracked download is in Sonarr's import pipeline.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum TrackedDownloadState {
        /// The download is still in progress.
        Downloading => "downloading",
        /// The download finished but cannot currently be imported.
        ImportBlocked => "importBlocked",
        /// The download finished and is queued to be imported.
        ImportPending => "importPending",
        /// The download is currently being imported.
        Importing => "importing",
        /// The download has been imported.
        Imported => "imported",
        /// The download failed and is queued for another import attempt.
        FailedPending => "failedPending",
        /// The download failed.
        Failed => "failed",
        /// The download is being ignored by the import pipeline.
        Ignored => "ignored",
    }
}

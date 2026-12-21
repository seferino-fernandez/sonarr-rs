//! The overall health of a tracked download.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The overall health of a tracked download, as reported by the download
    /// client.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum TrackedDownloadStatus {
        /// The download is healthy.
        Ok => "ok",
        /// The download has a non-fatal issue.
        Warning => "warning",
        /// The download has failed.
        Error => "error",
    }
}

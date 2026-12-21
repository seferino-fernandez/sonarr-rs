//! The current status of a queue item.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The current status of a queued download.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum QueueStatus {
        /// The status is not known.
        Unknown => "unknown",
        /// Queued, waiting to start.
        Queued => "queued",
        /// Paused.
        Paused => "paused",
        /// Actively downloading.
        Downloading => "downloading",
        /// Download completed.
        Completed => "completed",
        /// Download failed.
        Failed => "failed",
        /// Completed with a warning.
        Warning => "warning",
        /// Delayed before grabbing.
        Delay => "delay",
        /// The download client is unavailable.
        DownloadClientUnavailable => "downloadClientUnavailable",
        /// Falling back to another release or protocol.
        Fallback => "fallback",
    }
}

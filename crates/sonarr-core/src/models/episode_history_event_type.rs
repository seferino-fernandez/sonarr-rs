//! The kind of history event recorded for an episode.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The kind of history event recorded for an episode.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum EpisodeHistoryEventType {
        /// The event type is not known.
        Unknown => "unknown",
        /// A release was grabbed.
        Grabbed => "grabbed",
        /// A file was imported from the series folder.
        SeriesFolderImported => "seriesFolderImported",
        /// A file was imported from the download client's folder.
        DownloadFolderImported => "downloadFolderImported",
        /// A download failed.
        DownloadFailed => "downloadFailed",
        /// The episode's file was deleted.
        EpisodeFileDeleted => "episodeFileDeleted",
        /// Sonarr renamed the episode's file.
        EpisodeFileRenamed => "episodeFileRenamed",
        /// A download was ignored.
        DownloadIgnored => "downloadIgnored",
    }
}

impl EpisodeHistoryEventType {
    /// Sonarr's integer code for this event type, as the `eventType` history
    /// filter expects it. `None` for
    /// [`Other`](EpisodeHistoryEventType::Other), which has no
    /// known code.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::models::EpisodeHistoryEventType;
    ///
    /// assert_eq!(EpisodeHistoryEventType::Grabbed.code(), Some(1));
    /// assert_eq!(EpisodeHistoryEventType::Other("x".into()).code(), None);
    /// ```
    #[must_use]
    pub fn code(&self) -> Option<i32> {
        match self {
            Self::Unknown => Some(0),
            Self::Grabbed => Some(1),
            Self::SeriesFolderImported => Some(2),
            Self::DownloadFolderImported => Some(3),
            Self::DownloadFailed => Some(4),
            Self::EpisodeFileDeleted => Some(5),
            Self::EpisodeFileRenamed => Some(6),
            Self::DownloadIgnored => Some(7),
            Self::Other(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EpisodeHistoryEventType;

    #[test]
    fn event_type_codes_are_pinned() {
        let cases = [
            (EpisodeHistoryEventType::Unknown, Some(0)),
            (EpisodeHistoryEventType::Grabbed, Some(1)),
            (EpisodeHistoryEventType::SeriesFolderImported, Some(2)),
            (EpisodeHistoryEventType::DownloadFolderImported, Some(3)),
            (EpisodeHistoryEventType::DownloadFailed, Some(4)),
            (EpisodeHistoryEventType::EpisodeFileDeleted, Some(5)),
            (EpisodeHistoryEventType::EpisodeFileRenamed, Some(6)),
            (EpisodeHistoryEventType::DownloadIgnored, Some(7)),
            (EpisodeHistoryEventType::Other("future".into()), None),
        ];
        for (event_type, code) in cases {
            assert_eq!(event_type.code(), code, "{event_type}");
        }
    }
}

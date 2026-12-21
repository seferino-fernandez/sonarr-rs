//! Why Sonarr rejected a release (Sonarr v5).

use crate::models::wire_enum::wire_enum;

wire_enum! {
    open
    /// The machine-readable reason Sonarr rejected a release, carried by a
    /// [`DownloadRejectionResource`](crate::models::v5::DownloadRejectionResource).
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum DownloadRejectionReason {
        /// Unknown.
        Unknown => "unknown",
        /// Unknown series.
        UnknownSeries => "unknownSeries",
        /// Unknown episode.
        UnknownEpisode => "unknownEpisode",
        /// Matches another series.
        MatchesAnotherSeries => "matchesAnotherSeries",
        /// Unable to parse.
        UnableToParse => "unableToParse",
        /// Error.
        Error => "error",
        /// Decision error.
        DecisionError => "decisionError",
        /// Minimum age delay.
        MinimumAgeDelay => "minimumAgeDelay",
        /// Minimum age delay pushed.
        MinimumAgeDelayPushed => "minimumAgeDelayPushed",
        /// Series not monitored.
        SeriesNotMonitored => "seriesNotMonitored",
        /// Episode not monitored.
        EpisodeNotMonitored => "episodeNotMonitored",
        /// History recent cutoff met.
        HistoryRecentCutoffMet => "historyRecentCutoffMet",
        /// History cdh disabled cutoff met.
        HistoryCdhDisabledCutoffMet => "historyCdhDisabledCutoffMet",
        /// History higher preference.
        HistoryHigherPreference => "historyHigherPreference",
        /// History higher revision.
        HistoryHigherRevision => "historyHigherRevision",
        /// History cutoff met.
        HistoryCutoffMet => "historyCutoffMet",
        /// History custom format cutoff met.
        HistoryCustomFormatCutoffMet => "historyCustomFormatCutoffMet",
        /// History custom format score.
        HistoryCustomFormatScore => "historyCustomFormatScore",
        /// History custom format score increment.
        HistoryCustomFormatScoreIncrement => "historyCustomFormatScoreIncrement",
        /// History upgrades not allowed.
        HistoryUpgradesNotAllowed => "historyUpgradesNotAllowed",
        /// No matching tag.
        NoMatchingTag => "noMatchingTag",
        /// Propers disabled.
        PropersDisabled => "propersDisabled",
        /// Proper for old file.
        ProperForOldFile => "properForOldFile",
        /// Wrong episode.
        WrongEpisode => "wrongEpisode",
        /// Wrong season.
        WrongSeason => "wrongSeason",
        /// Wrong series.
        WrongSeries => "wrongSeries",
        /// Full season.
        FullSeason => "fullSeason",
        /// Unknown runtime.
        UnknownRuntime => "unknownRuntime",
        /// Below minimum size.
        BelowMinimumSize => "belowMinimumSize",
        /// Above maximum size.
        AboveMaximumSize => "aboveMaximumSize",
        /// Already imported same hash.
        AlreadyImportedSameHash => "alreadyImportedSameHash",
        /// Already imported same name.
        AlreadyImportedSameName => "alreadyImportedSameName",
        /// Unknown release group.
        UnknownReleaseGroup => "unknownReleaseGroup",
        /// Release group does not match.
        ReleaseGroupDoesNotMatch => "releaseGroupDoesNotMatch",
        /// Indexer disabled.
        IndexerDisabled => "indexerDisabled",
        /// Blocklisted.
        Blocklisted => "blocklisted",
        /// Custom format minimum score.
        CustomFormatMinimumScore => "customFormatMinimumScore",
        /// Minimum free space.
        MinimumFreeSpace => "minimumFreeSpace",
        /// Full season not aired.
        FullSeasonNotAired => "fullSeasonNotAired",
        /// Maximum size exceeded.
        MaximumSizeExceeded => "maximumSizeExceeded",
        /// Minimum age.
        MinimumAge => "minimumAge",
        /// Maximum age.
        MaximumAge => "maximumAge",
        /// Multi season.
        MultiSeason => "multiSeason",
        /// Sample.
        Sample => "sample",
        /// Protocol disabled.
        ProtocolDisabled => "protocolDisabled",
        /// Quality not wanted.
        QualityNotWanted => "qualityNotWanted",
        /// Quality upgrades disabled.
        QualityUpgradesDisabled => "qualityUpgradesDisabled",
        /// Queue higher preference.
        QueueHigherPreference => "queueHigherPreference",
        /// Queue higher revision.
        QueueHigherRevision => "queueHigherRevision",
        /// Queue cutoff met.
        QueueCutoffMet => "queueCutoffMet",
        /// Queue custom format cutoff met.
        QueueCustomFormatCutoffMet => "queueCustomFormatCutoffMet",
        /// Queue custom format score.
        QueueCustomFormatScore => "queueCustomFormatScore",
        /// Queue custom format score increment.
        QueueCustomFormatScoreIncrement => "queueCustomFormatScoreIncrement",
        /// Queue upgrades not allowed.
        QueueUpgradesNotAllowed => "queueUpgradesNotAllowed",
        /// Queue propers disabled.
        QueuePropersDisabled => "queuePropersDisabled",
        /// Raw.
        Raw => "raw",
        /// Must contain missing.
        MustContainMissing => "mustContainMissing",
        /// Must not contain present.
        MustNotContainPresent => "mustNotContainPresent",
        /// Repack disabled.
        RepackDisabled => "repackDisabled",
        /// Repack unknown release group.
        RepackUnknownReleaseGroup => "repackUnknownReleaseGroup",
        /// Repack release group does not match.
        RepackReleaseGroupDoesNotMatch => "repackReleaseGroupDoesNotMatch",
        /// Existing file has more episodes.
        ExistingFileHasMoreEpisodes => "existingFileHasMoreEpisodes",
        /// Ambiguous numbering.
        AmbiguousNumbering => "ambiguousNumbering",
        /// Not season pack.
        NotSeasonPack => "notSeasonPack",
        /// Split episode.
        SplitEpisode => "splitEpisode",
        /// Minimum seeders.
        MinimumSeeders => "minimumSeeders",
        /// Disk higher preference.
        DiskHigherPreference => "diskHigherPreference",
        /// Disk higher revision.
        DiskHigherRevision => "diskHigherRevision",
        /// Disk cutoff met.
        DiskCutoffMet => "diskCutoffMet",
        /// Disk custom format cutoff met.
        DiskCustomFormatCutoffMet => "diskCustomFormatCutoffMet",
        /// Disk custom format score.
        DiskCustomFormatScore => "diskCustomFormatScore",
        /// Disk custom format score increment.
        DiskCustomFormatScoreIncrement => "diskCustomFormatScoreIncrement",
        /// Disk upgrades not allowed.
        DiskUpgradesNotAllowed => "diskUpgradesNotAllowed",
        /// Disk not upgrade.
        DiskNotUpgrade => "diskNotUpgrade",
        /// Before air date.
        BeforeAirDate => "beforeAirDate",
    }
}

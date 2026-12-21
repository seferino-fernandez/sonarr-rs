//! Which episodes of a series to monitor when it is added.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Which episodes to monitor when adding a series or applying season monitoring.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum MonitorTypes {
        /// The monitor type is not known.
        #[cfg_attr(feature = "clap", value(skip))]
        #[cfg_attr(feature = "schema", schemars(skip))]
        Unknown => "unknown",
        /// Monitor every episode except specials.
        All => "all",
        /// Monitor episodes that have not aired yet.
        Future => "future",
        /// Monitor episodes that have no file or have not aired yet.
        Missing => "missing",
        /// Monitor episodes that have a file or have not aired yet.
        Existing => "existing",
        /// Monitor only the first season.
        FirstSeason => "firstSeason",
        /// Monitor only the last season.
        LastSeason => "lastSeason",
        /// Monitor only the latest season.
        #[cfg_attr(feature = "clap", value(skip))]
        #[cfg_attr(feature = "schema", schemars(skip))]
        LatestSeason => "latestSeason",
        /// Monitor only the first episode of the first season.
        Pilot => "pilot",
        /// Monitor episodes that aired in the last 90 days or have not aired yet.
        Recent => "recent",
        /// Monitor specials (season 0), leaving other seasons unchanged.
        MonitorSpecials => "monitorSpecials",
        /// Unmonitor specials (season 0), leaving other seasons unchanged.
        UnmonitorSpecials => "unmonitorSpecials",
        /// Unmonitor every episode and the series itself.
        None => "none",
        /// Make no changes: Sonarr returns before saving, so the series and
        /// season flags sent in the same request are not applied either.
        Skip => "skip",
    }
}

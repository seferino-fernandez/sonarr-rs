//! Which date a media management setting uses when it needs a file's date.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Which date Sonarr uses for date-based file operations.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum FileDateType {
        /// Do not change the file's date.
        None => "none",
        /// Use the episode's local air date.
        LocalAirDate => "localAirDate",
        /// Use the episode's UTC air date.
        UtcAirDate => "utcAirDate",
    }
}

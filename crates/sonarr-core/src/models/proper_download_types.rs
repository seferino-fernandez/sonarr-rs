//! Whether proper and repack releases are preferred over the originals.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Whether Sonarr downloads propers and repacks in preference to the original
    /// release.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ProperDownloadTypes {
        /// Prefer propers and repacks, and upgrade existing files to them.
        PreferAndUpgrade => "preferAndUpgrade",
        /// Do not upgrade existing files to propers or repacks.
        DoNotUpgrade => "doNotUpgrade",
        /// Do not prefer propers or repacks at all.
        DoNotPrefer => "doNotPrefer",
    }
}

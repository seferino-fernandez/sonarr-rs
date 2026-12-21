//! The protocol a release or download client uses.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The protocol a release or download client uses.
    ///
    /// # Examples
    ///
    /// ```
    /// use sonarr_core::models::DownloadProtocol;
    ///
    /// let json = serde_json::to_string(&DownloadProtocol::Torrent)?;
    /// assert_eq!(json, r#""torrent""#);
    /// assert_eq!(DownloadProtocol::Torrent.to_string(), "torrent");
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[cfg_attr(
        feature = "schema",
        schemars(description = "The protocol a release or download client uses.")
    )]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum DownloadProtocol {
        /// The protocol is not known.
        Unknown => "unknown",
        /// Usenet.
        Usenet => "usenet",
        /// Peer-to-peer torrent downloads.
        Torrent => "torrent",
    }
}

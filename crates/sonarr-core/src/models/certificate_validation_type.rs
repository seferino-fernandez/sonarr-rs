//! How strictly Sonarr validates SSL certificates.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How strictly Sonarr validates SSL certificates on outgoing connections.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum CertificateValidationType {
        /// Validate certificates on all connections.
        Enabled => "enabled",
        /// Skip validation for connections to local addresses.
        DisabledForLocalAddresses => "disabledForLocalAddresses",
        /// Skip certificate validation entirely.
        Disabled => "disabled",
    }
}

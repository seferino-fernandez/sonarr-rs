//! Whether authentication applies to every request or only remote ones.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Whether Sonarr requires authentication for all requests or exempts local
    /// addresses.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum AuthenticationRequiredType {
        /// Require authentication for all requests.
        Enabled => "enabled",
        /// Do not require authentication for requests from local addresses.
        DisabledForLocalAddresses => "disabledForLocalAddresses",
        /// Authentication is not required for requests from localhost.
        DisabledForLocalhost => "disabledForLocalhost",
    }
}

//! The authentication method used to access Sonarr.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The authentication method Sonarr uses for its UI and API.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum AuthenticationType {
        /// No authentication is required.
        None => "none",
        /// HTTP basic authentication.
        Basic => "basic",
        /// Form-based login.
        Forms => "forms",
        /// Authentication is handled externally (e.g. by a reverse proxy).
        External => "external",
        /// `OpenID` Connect single sign-on.
        Oidc => "oidc",
    }
}

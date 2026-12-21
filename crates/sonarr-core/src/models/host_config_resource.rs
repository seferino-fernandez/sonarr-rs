//! Sonarr's host-level settings: networking, authentication, logging,
//! updates, proxy, and backups.

use crate::models;
use serde::{Deserialize, Serialize};

/// Sonarr's host-level settings (networking, authentication, logging,
/// updates, proxy, and backups).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostConfigResource {
    /// Sonarr's database id for the host config.
    pub id: Option<i32>,
    /// The IP address Sonarr binds to.
    pub bind_address: Option<String>,
    /// The port Sonarr listens on for HTTP.
    pub port: Option<i32>,
    /// The port Sonarr listens on for HTTPS.
    pub ssl_port: Option<i32>,
    /// Whether HTTPS is enabled.
    pub enable_ssl: Option<bool>,
    /// Whether Sonarr opens a browser window on startup.
    pub launch_browser: Option<bool>,
    /// The authentication scheme used to log in.
    pub authentication_method: Option<models::AuthenticationType>,
    /// Which requests require authentication.
    pub authentication_required: Option<models::AuthenticationRequiredType>,
    /// Whether anonymous usage analytics are sent.
    pub analytics_enabled: Option<bool>,
    /// The login username.
    pub username: Option<String>,
    /// The login password.
    pub password: Option<String>,
    /// A confirmation copy of the login password.
    pub password_confirmation: Option<String>,
    /// The minimum severity written to the log file.
    pub log_level: Option<String>,
    /// The maximum size of a log file, in megabytes.
    pub log_size_limit: Option<i32>,
    /// The minimum severity written to the console.
    pub console_log_level: Option<String>,
    /// The update branch Sonarr tracks.
    pub branch: Option<String>,
    /// Sonarr's API key.
    pub api_key: Option<String>,
    /// Path to the SSL certificate file.
    pub ssl_cert_path: Option<String>,
    /// The SSL certificate's password.
    pub ssl_cert_password: Option<String>,
    /// The URL base Sonarr is served under (for reverse proxies).
    pub url_base: Option<String>,
    /// The instance name shown in the browser title and notifications.
    pub instance_name: Option<String>,
    /// The externally reachable URL for this instance.
    pub application_url: Option<String>,
    /// Whether Sonarr installs updates automatically.
    pub update_automatically: Option<bool>,
    /// How Sonarr applies updates.
    pub update_mechanism: Option<models::UpdateMechanism>,
    /// Path to a script run after an update.
    pub update_script_path: Option<String>,
    /// Whether outgoing requests are routed through a proxy.
    pub proxy_enabled: Option<bool>,
    /// The proxy's protocol.
    pub proxy_type: Option<models::ProxyType>,
    /// The proxy server's hostname.
    pub proxy_hostname: Option<String>,
    /// The proxy server's port.
    pub proxy_port: Option<i32>,
    /// The proxy's username.
    pub proxy_username: Option<String>,
    /// The proxy's password.
    pub proxy_password: Option<String>,
    /// Hosts to bypass the proxy for.
    pub proxy_bypass_filter: Option<String>,
    /// Whether local addresses bypass the proxy.
    pub proxy_bypass_local_addresses: Option<bool>,
    /// How strictly SSL certificates are validated.
    pub certificate_validation: Option<models::CertificateValidationType>,
    /// The folder backups are written to.
    pub backup_folder: Option<String>,
    /// How often Sonarr takes automatic backups.
    pub backup_interval: Option<i32>,
    /// How long backups are kept, in days.
    pub backup_retention: Option<i32>,
    /// Whether CGNAT IP ranges are trusted for authentication bypass.
    pub trust_cgnat_ip_addresses: Option<bool>,
    /// Host names Sonarr accepts requests for.
    pub allowed_hosts: Option<String>,
    /// Networks Sonarr treats as trusted.
    pub trusted_networks: Option<String>,
    /// Path to the SSL private key file.
    pub ssl_key_path: Option<String>,
    /// The `OpenID` Connect provider's authority URL.
    pub oidc_authority: Option<String>,
    /// The `OpenID` Connect client id.
    pub oidc_client_id: Option<String>,
    /// The `OpenID` Connect client secret.
    pub oidc_client_secret: Option<String>,
    /// The `OpenID` Connect claim that identifies the user.
    pub oidc_user_identifier: Option<String>,
    /// The `OpenID` Connect scopes to request.
    pub oidc_scopes: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}

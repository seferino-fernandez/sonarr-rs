//! System and runtime status for the Sonarr instance.

use crate::models;
use serde::{Deserialize, Serialize};

/// Status of the running Sonarr instance: version, platform, and runtime
/// environment.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResource {
    /// The application's display name.
    pub app_name: Option<String>,
    /// The instance name shown in the browser title and notifications.
    pub instance_name: Option<String>,
    /// The running Sonarr version.
    pub version: Option<String>,
    /// When this build of Sonarr was compiled.
    pub build_time: Option<jiff::Timestamp>,
    /// Whether Sonarr is running a debug build.
    pub is_debug: Option<bool>,
    /// Whether Sonarr is running a production build.
    pub is_production: Option<bool>,
    /// Whether the current process has administrator privileges.
    pub is_admin: Option<bool>,
    /// Whether Sonarr is running as a user-interactive process.
    pub is_user_interactive: Option<bool>,
    /// The path Sonarr was launched from.
    pub startup_path: Option<String>,
    /// The path to Sonarr's application data folder.
    pub app_data: Option<String>,
    /// The host operating system's name.
    pub os_name: Option<String>,
    /// The host operating system's version.
    pub os_version: Option<String>,
    /// Whether Sonarr is running on .NET (Core).
    pub is_net_core: Option<bool>,
    /// Whether the host operating system is Linux.
    pub is_linux: Option<bool>,
    /// Whether the host operating system is macOS.
    pub is_osx: Option<bool>,
    /// Whether the host operating system is Windows.
    pub is_windows: Option<bool>,
    /// Whether Sonarr is running inside a Docker container.
    pub is_docker: Option<bool>,
    /// How the Sonarr process is running (console, service, or tray).
    pub mode: Option<models::RuntimeMode>,
    /// The update branch Sonarr is tracking.
    pub branch: Option<String>,
    /// The authentication scheme used to log in.
    pub authentication: Option<models::AuthenticationType>,
    /// The SQLite version Sonarr is using.
    pub sqlite_version: Option<String>,
    /// The database's current schema migration version.
    pub migration_version: Option<i32>,
    /// The URL base Sonarr is served under (for reverse proxies).
    pub url_base: Option<String>,
    /// The .NET runtime version Sonarr is running on.
    pub runtime_version: Option<String>,
    /// The name of the .NET runtime Sonarr is running on.
    pub runtime_name: Option<String>,
    /// When the current Sonarr process started.
    pub start_time: Option<jiff::Timestamp>,
    /// The installed package's version, if Sonarr was installed via a package
    /// manager.
    pub package_version: Option<String>,
    /// The installed package's author, if Sonarr was installed via a package
    /// manager.
    pub package_author: Option<String>,
    /// How the installed package is updated.
    pub package_update_mechanism: Option<models::UpdateMechanism>,
    /// A message describing the package update mechanism.
    pub package_update_mechanism_message: Option<String>,
    /// The database engine's version.
    pub database_version: Option<String>,
    /// Which database engine Sonarr is using.
    pub database_type: Option<models::DatabaseType>,
    /// Whether Sonarr is running inside a container.
    pub is_containerized: Option<bool>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}

//! How Sonarr installs updates.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How Sonarr installs updates to itself.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum UpdateMechanism {
        /// Sonarr's built-in updater installs updates.
        BuiltIn => "builtIn",
        /// A user-provided script installs updates.
        Script => "script",
        /// An external process installs updates.
        External => "external",
        /// The system's APT package manager installs updates.
        Apt => "apt",
        /// The Docker image is updated externally.
        Docker => "docker",
    }
}

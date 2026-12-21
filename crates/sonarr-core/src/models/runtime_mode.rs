//! How the Sonarr process is running.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How the Sonarr process is running.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum RuntimeMode {
        /// Running as a console application.
        Console => "console",
        /// Running as a system service.
        Service => "service",
        /// Running as a system tray application.
        Tray => "tray",
    }
}

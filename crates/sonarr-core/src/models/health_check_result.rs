//! The severity of a Sonarr health check result.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The severity of a health check result.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum HealthCheckResult {
        /// The check passed.
        Ok => "ok",
        /// The check found something worth noting but not urgent.
        Notice => "notice",
        /// The check found a problem that should be addressed.
        Warning => "warning",
        /// The check found a serious problem.
        Error => "error",
    }
}

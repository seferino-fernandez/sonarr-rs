//! The severity of a [`ProviderMessage`](crate::models::ProviderMessage).

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The severity of a provider status message.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ProviderMessageType {
        /// Informational.
        Info => "info",
        /// A warning.
        Warning => "warning",
        /// An error.
        Error => "error",
    }
}

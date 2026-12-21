//! How sensitive a config field's value is, for display purposes.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// How sensitive a config field's value is, controlling how it is masked in the
    /// UI.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum PrivacyLevel {
        /// Not sensitive; shown as-is.
        Normal => "normal",
        /// A password; masked in the UI.
        Password => "password",
        /// An API key; masked in the UI.
        ApiKey => "apiKey",
        /// A user name; treated as sensitive.
        UserName => "userName",
    }
}

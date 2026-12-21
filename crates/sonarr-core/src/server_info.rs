//! What the connected Sonarr server reports about itself: its application
//! version and the API versions it serves.
//!
//! [`System::server_info`](crate::client::System::server_info) detects
//! this once per client. The result feeds status output, such as
//! [`ServerInfo::v3_deprecation_notice`], and, with the `v5` feature, the
//! check that a v5-only method makes before it sends anything.

/// The connected server's application version and API versions.
///
/// Serializes with camelCase keys.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// Sonarr's application version, from the `X-Application-Version` header
    /// of `GET /api`, or from `system/status` when that header is absent.
    /// `None` when neither is available.
    pub app_version: Option<String>,
    /// The API version the server reports as current, such as `v3` or `v5`.
    /// `None` when `GET /api` could not be read.
    pub api_current: Option<String>,
    /// API versions the server still serves but reports as deprecated.
    pub api_deprecated: Vec<String>,
}

impl ServerInfo {
    /// The notice to show when the server prefers another API version and
    /// lists v3, which sonarr-rs speaks, as deprecated.
    ///
    /// `Some` only when [`api_current`](Self::api_current) is known and
    /// [`api_deprecated`](Self::api_deprecated) contains exactly `"v3"`.
    pub fn v3_deprecation_notice(&self) -> Option<String> {
        let current = self.api_current.as_deref()?;
        self.api_deprecated
            .iter()
            .any(|version| version == "v3")
            .then(|| {
                format!(
                    "Server prefers API {current}; v3, which sonarr-rs uses, is deprecated on this server."
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::ServerInfo;

    fn info(current: Option<&str>, deprecated: &[&str]) -> ServerInfo {
        ServerInfo {
            app_version: None,
            api_current: current.map(str::to_owned),
            api_deprecated: deprecated.iter().map(|v| (*v).to_owned()).collect(),
        }
    }

    #[test]
    fn notice_names_the_current_version_when_v3_is_deprecated() {
        assert_eq!(
            info(Some("v5"), &["v3"]).v3_deprecation_notice().as_deref(),
            Some("Server prefers API v5; v3, which sonarr-rs uses, is deprecated on this server.")
        );
    }

    #[test]
    fn no_notice_when_v3_is_not_deprecated() {
        assert_eq!(info(Some("v3"), &[]).v3_deprecation_notice(), None);
    }

    #[test]
    fn no_notice_when_the_current_version_is_unknown() {
        assert_eq!(info(None, &["v3"]).v3_deprecation_notice(), None);
    }

    #[test]
    fn deprecated_match_is_exact_and_case_sensitive() {
        assert_eq!(info(Some("v5"), &["V3"]).v3_deprecation_notice(), None);
        assert_eq!(info(Some("v5"), &["v3.1"]).v3_deprecation_notice(), None);
    }

    #[test]
    fn serializes_with_camel_case_keys() {
        let value = serde_json::to_value(ServerInfo {
            app_version: Some("5.0.0.1".to_owned()),
            ..info(Some("v5"), &["v3"])
        })
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "appVersion": "5.0.0.1",
                "apiCurrent": "v5",
                "apiDeprecated": ["v3"]
            })
        );
    }
}

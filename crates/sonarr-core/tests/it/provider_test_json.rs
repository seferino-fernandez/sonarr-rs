//! Pins the serialized JSON text of the provider test-result types. The CLI and
//! MCP both emit these types directly, so their output is this exact text.
//! Exact string equality (not parsed-value equality) also pins key order.

use sonarr_core::client::providers::{
    ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure,
};

fn warning() -> ProviderValidationFailure {
    ProviderValidationFailure {
        property_name: "tvCategory".to_string(),
        error_message: "Category does not exist".to_string(),
        severity: "warning".to_string(),
        is_warning: true,
    }
}

const WARNING_JSON: &str = r#"{"errorMessage":"Category does not exist","isWarning":true,"propertyName":"tvCategory","severity":"warning"}"#;

#[test]
fn validation_failure_serializes_with_alphabetical_keys() {
    assert_eq!(serde_json::to_string(&warning()).unwrap(), WARNING_JSON);
}

#[test]
fn a_provider_test_result_serializes_to_its_exact_json_text() {
    let result = ProviderTestResult {
        is_valid: false,
        validation_failures: vec![warning()],
    };
    assert_eq!(
        serde_json::to_string(&result).unwrap(),
        format!(r#"{{"isValid":false,"validationFailures":[{WARNING_JSON}]}}"#)
    );
}

#[test]
fn test_all_result_serializes_exact_json_text() {
    let results = vec![ProviderTestAllResult {
        id: sonarr_core::models::IndexerId::try_from(3).unwrap(),
        name: "SABnzbd".to_string(),
        is_valid: false,
        validation_failures: vec![warning()],
    }];
    assert_eq!(
        serde_json::to_string(&results).unwrap(),
        format!(
            r#"[{{"id":3,"isValid":false,"name":"SABnzbd","validationFailures":[{WARNING_JSON}]}}]"#
        )
    );
}

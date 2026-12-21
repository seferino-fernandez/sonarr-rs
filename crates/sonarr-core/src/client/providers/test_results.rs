//! Provider test results and the requests that produce them.

use std::collections::HashMap;

use serde::de::DeserializeOwned;

use crate::client::{Query, SonarrClient};
use crate::request_spec::spec;
use crate::transport::deserialization;
use crate::{Error, Result, models};

/// A single provider validation failure (one field that failed to validate).
///
/// Serializes with camelCase keys (the CLI and MCP JSON shape). Fields are
/// declared in alphabetical order of their serialized names because the JSON
/// output lists keys alphabetically.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderValidationFailure {
    /// Human-readable reason the field failed.
    pub error_message: String,
    /// Whether Sonarr flagged the failure as a warning, via a top-level
    /// `isWarning` or `customState.isWarning`. Warnings raised with
    /// `AsWarning()` usually arrive only in `customState`, with `severity`
    /// left at `error`.
    pub is_warning: bool,
    /// The provider field that failed validation.
    pub property_name: String,
    /// The failure's severity as Sonarr sent it (`error`, `warning` or
    /// `info`); empty when the server omits it or sends null.
    pub severity: String,
}

/// Outcome of testing one provider's configuration.
///
/// `validation_failures` is empty when the provider validates cleanly.
///
/// Serializes with camelCase keys. Fields are declared in alphabetical order
/// of their serialized names because the JSON output lists keys
/// alphabetically.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestResult {
    /// Whether the provider configuration is valid.
    pub is_valid: bool,
    /// Validation failures (empty when `is_valid` is `true`).
    pub validation_failures: Vec<ProviderValidationFailure>,
}

/// One provider's result within a test-all sweep.
///
/// Sonarr never sends a provider name in `testall` responses; the client fills
/// `name` from the matching provider list, leaving it empty for unknown ids.
///
/// Serializes with camelCase keys. Fields are declared in alphabetical order
/// of their serialized names because the JSON output lists keys
/// alphabetically.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestAllResult<Id> {
    /// The provider's id.
    pub id: Id,
    /// Whether the provider configuration is valid.
    pub is_valid: bool,
    /// The provider's name.
    pub name: String,
    /// Validation failures (empty when `is_valid` is `true`).
    pub validation_failures: Vec<ProviderValidationFailure>,
}

/// Wire shape of a single validation failure entry.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireValidationFailure {
    #[serde(default)]
    property_name: String,
    #[serde(default)]
    error_message: String,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    is_warning: Option<bool>,
    /// Only `customState.isWarning` is read; any other content is ignored.
    #[serde(default)]
    custom_state: Option<serde_json::Value>,
}

/// Wire shape of one entry in a `testall` response array.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireTestAllResult<Id> {
    // `id` and `isValid` are required so a 400 carrying some other array (such
    // as bare validation failures) is not mistaken for a results array.
    id: Id,
    is_valid: bool,
    /// Sonarr may send `null` here; it parses as no failures.
    #[serde(default)]
    validation_failures: Option<Vec<WireValidationFailure>>,
}

impl From<WireValidationFailure> for ProviderValidationFailure {
    fn from(wire: WireValidationFailure) -> Self {
        Self {
            property_name: wire.property_name,
            error_message: wire.error_message,
            severity: wire.severity.unwrap_or_default(),
            is_warning: wire.is_warning == Some(true)
                || wire
                    .custom_state
                    .as_ref()
                    .and_then(|state| state.get("isWarning"))
                    .and_then(serde_json::Value::as_bool)
                    == Some(true),
        }
    }
}

/// Fills blank `name`s in `results` from a `id -> name` map; non-blank names and
/// unknown ids are left untouched.
pub(super) fn fill_names<Id: Eq + std::hash::Hash>(
    results: &mut [ProviderTestAllResult<Id>],
    names: &HashMap<Id, String>,
) {
    for r in results.iter_mut().filter(|r| r.name.is_empty()) {
        if let Some(name) = names.get(&r.id) {
            r.name.clone_from(name);
        }
    }
}

/// Tests one provider's configuration by sending it to `/{kind}/test`.
///
/// `kind` is the path segment (`"indexer"` or `"downloadclient"`). A 2xx
/// (empty body) means valid; a 400 carries a JSON array of validation
/// failures and is reported as `is_valid: false` (a successful test whose
/// subject failed validation), not as an error.
///
/// # Errors
///
/// See [errors](crate#errors). A 400 whose body is not a validation
/// failure array is [`Error::Deserialization`].
pub(super) async fn provider_test(
    client: &SonarrClient,
    kind: &str,
    body: serde_json::Value,
    force_test: models::ForceTest,
) -> Result<ProviderTestResult> {
    let query = Query::default().opt("forceTest", force_test.is_yes().then_some(true));
    match client
        .send(
            spec!(POST V3 {kind} "test")
                .query(&query.pairs())
                .json(&body)?,
        )
        .await
    {
        Ok(_) => Ok(ProviderTestResult {
            is_valid: true,
            validation_failures: Vec::new(),
        }),
        Err(Error::Api(api)) if api.status() == 400 => {
            let wire: Vec<WireValidationFailure> = serde_json::from_str(api.message())
                .map_err(|source| deserialization("POST /api/v3/{kind}/test", source))?;
            Ok(ProviderTestResult {
                is_valid: false,
                validation_failures: wire.into_iter().map(Into::into).collect(),
            })
        }
        Err(error) => Err(error),
    }
}

/// Tests every configured provider via `POST /{kind}/testall`.
///
/// Parses the per-provider results array. Sonarr answers 400 with the same
/// array when any provider fails, so a 400 whose body is a results array is
/// `Ok`; any other 400 body is [`Error::Api`]. Names are left blank for the
/// caller to backfill.
///
/// # Errors
///
/// See [errors](crate#errors).
pub(super) async fn provider_test_all<Id: DeserializeOwned>(
    client: &SonarrClient,
    kind: &str,
) -> Result<Vec<ProviderTestAllResult<Id>>> {
    let wire: Vec<WireTestAllResult<Id>> = match client.call(spec!(POST V3 {kind} "testall")).await
    {
        Ok(wire) => wire,
        Err(Error::Api(api)) if api.status() == 400 => match serde_json::from_str(api.message()) {
            Ok(wire) => wire,
            Err(_) => return Err(Error::Api(api)),
        },
        Err(error) => return Err(error),
    };
    Ok(wire
        .into_iter()
        .map(|w| ProviderTestAllResult {
            id: w.id,
            name: String::new(),
            is_valid: w.is_valid,
            validation_failures: w
                .validation_failures
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{ProviderTestAllResult, fill_names};

    fn result(id: i32, name: &str) -> ProviderTestAllResult<i32> {
        ProviderTestAllResult {
            id,
            name: name.to_string(),
            is_valid: true,
            validation_failures: Vec::new(),
        }
    }

    #[test]
    fn fills_blank_names_by_id() {
        let mut results = vec![result(1, ""), result(2, "Already Named"), result(9, "")];
        let names = HashMap::from([(1, "DrunkenSlug".to_string()), (2, "Other".to_string())]);
        fill_names(&mut results, &names);
        assert_eq!(results[0].name, "DrunkenSlug"); // blank filled
        assert_eq!(results[1].name, "Already Named"); // non-blank untouched
        assert_eq!(results[2].name, ""); // unknown id stays blank
    }
}

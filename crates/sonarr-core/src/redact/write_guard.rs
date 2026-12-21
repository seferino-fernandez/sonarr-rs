//! Refuses provider writes that would send a presented mask back as data.
//!
//! A masked provider secret is never sent with changed settings: Sonarr keeps
//! the stored value when the mask is sent back on update, so the provider
//! updates refuse one that keeps a masked secret while changing
//! `implementation`, `configContract` or any other `fields[]` value. Sonarr
//! restores only `password` and `apiKey` fields, so an update that sends the
//! mask in place of any other field presented masked is refused too. Because
//! Sonarr binds keys case-insensitively, they also refuse a body that spells
//! `id`, `fields`, `implementation`, `configContract` or a field's `name`,
//! `value` or `privacy` in another letter case. They refuse a resource whose
//! flattened `extra` map holds `id`, `fields`, `implementation` or
//! `configContract` spelled exactly, or a field whose `extra` holds `name`,
//! `value` or `privacy`, because that key would be sent twice.

use super::mask::is_masked;
use super::secret_properties::{is_restored_by_server, is_secret_field};
use crate::client::providers::ProviderResource;
use crate::models;

/// Top-level provider keys the masked-secret guard reads, spelled as Sonarr
/// expects them.
const PROVIDER_GUARDED_KEYS: &[&str] = &["id", "fields", "implementation", "configContract"];

/// Per-field provider keys the masked-secret guard reads, spelled as Sonarr
/// expects them.
const PROVIDER_GUARDED_FIELD_KEYS: &[&str] = &["name", "value", "privacy"];

/// Reports whether `key` equals `expected` ignoring case: both have the same
/// number of characters, and each pair of characters has equal Unicode
/// uppercase or equal Unicode lowercase forms.
///
/// This is deliberately stricter than Sonarr's binding. It matches every ASCII
/// case variant Sonarr binds through `PropertyNameCaseInsensitive`, plus
/// non-ASCII lookalikes such as `fıelds` (dotless `ı`) or `fieldſ` (long `ſ`)
/// that only .NET's globalization-invariant mode might fold. Refusing those
/// costs nothing, because Sonarr's keys are plain ASCII camelCase.
fn equals_ignoring_case(key: &str, expected: &str) -> bool {
    key.chars().count() == expected.chars().count()
        && key.chars().zip(expected.chars()).all(|(a, b)| {
            a.to_uppercase().eq(b.to_uppercase()) || a.to_lowercase().eq(b.to_lowercase())
        })
}

/// The guarded key `key` is a case variant of, when it is not spelled exactly
/// as one of `guarded`.
fn case_variant_of(key: &str, guarded: &[&'static str]) -> Option<&'static str> {
    guarded
        .iter()
        .copied()
        .find(|expected| key != *expected && equals_ignoring_case(key, expected))
}

/// Names each case-variant guarded key of the field at `key[index]`.
fn push_field_key_variants<'a>(
    offending: &mut Vec<String>,
    key: &str,
    index: usize,
    field_keys: impl Iterator<Item = &'a String>,
) {
    for field_key in field_keys {
        if let Some(expected) = case_variant_of(field_key, PROVIDER_GUARDED_FIELD_KEYS) {
            offending.push(format!("{key}[{index}].{field_key} (use {expected})"));
        }
    }
}

/// Refuses a typed provider resource that spells a key the masked-secret
/// guard reads in another letter case.
///
/// Sonarr binds request bodies case-insensitively, but the guard reads only
/// the exact keys, so a case variant would reach Sonarr unchecked. Case is
/// compared per character on Unicode uppercase and lowercase forms, a superset
/// of ASCII case folding. At the top level, `id`, `fields`, `implementation`
/// and `configContract` must be spelled exactly. In every object of the
/// `fields` array, and of any array under a case variant of `fields`, `name`,
/// `value` and `privacy` must be spelled exactly. Other keys, such as server
/// fields the models don't type, are not checked.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when such a key
/// exists, naming each one with the spelling Sonarr expects but no values.
pub(crate) fn refuse_case_variant_provider_keys<R: ProviderResource>(
    provider: &R,
) -> crate::Result<()> {
    let object = provider.extra();
    let mut offending = Vec::new();
    for key in object.keys() {
        if let Some(expected) = case_variant_of(key, PROVIDER_GUARDED_KEYS) {
            offending.push(format!("{key} (use {expected})"));
        }
    }
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    if !object.contains_key("fields") {
        keys.push("fields");
        keys.sort_unstable();
    }
    for key in keys {
        if !equals_ignoring_case(key, "fields") {
            continue;
        }
        if key == "fields" {
            for (index, field) in provider.fields().iter().enumerate() {
                push_field_key_variants(&mut offending, key, index, field.extra.keys());
            }
            continue;
        }
        let Some(fields) = object.get(key).and_then(serde_json::Value::as_array) else {
            continue;
        };
        for (index, field) in fields.iter().enumerate() {
            let Some(field) = field.as_object() else {
                continue;
            };
            push_field_key_variants(&mut offending, key, index, field.keys());
        }
    }
    if offending.is_empty() {
        return Ok(());
    }
    let field = offending.join(", ");
    Err(crate::Error::invalid_input(
        field.clone(),
        format!(
            "provider key spelled in another letter case would hide a masked secret from \
             its stored-settings check: {field}; use Sonarr's exact camelCase key names"
        ),
    ))
}

/// Refuses a provider resource whose flattened `extra` maps spell a key the
/// masked-secret guard reads exactly.
///
/// An `extra` key is serialized after the typed fields, so an exact guarded
/// key there sends a second copy of a typed field and Sonarr binds the last
/// one. The guard reads typed fields, so a duplicate could make it
/// check one value while Sonarr binds another. In the resource's own `extra`,
/// `id`, `fields`, `implementation` and `configContract` are refused. In the
/// `extra` of each entry of `fields`, `name`, `value` and `privacy` are
/// refused. Other keys, such as server fields the models don't type, are not
/// checked.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when such a key
/// exists, naming each one with its location (`extra.<key>` or
/// `fields[<i>].extra.<key>`) but no values.
pub(crate) fn refuse_exact_provider_keys_in_extra(
    extra: &models::UnknownFields,
    fields: &[models::Field],
) -> crate::Result<()> {
    let mut offending: Vec<String> = extra
        .keys()
        .filter(|key| PROVIDER_GUARDED_KEYS.contains(&key.as_str()))
        .map(|key| format!("extra.{key}"))
        .collect();
    for (index, field) in fields.iter().enumerate() {
        offending.extend(
            field
                .extra
                .keys()
                .filter(|key| PROVIDER_GUARDED_FIELD_KEYS.contains(&key.as_str()))
                .map(|key| format!("fields[{index}].extra.{key}")),
        );
    }
    if offending.is_empty() {
        return Ok(());
    }
    let field = offending.join(", ");
    Err(crate::Error::invalid_input(
        field.clone(),
        format!(
            "provider key in an extra map duplicates a typed field and would hide a masked \
             secret from its stored-settings check: {field}; set it on the typed field instead"
        ),
    ))
}

/// Reports whether any typed `fields[]` entry holds [`REDACTION_MASK`](super::REDACTION_MASK).
pub(crate) fn provider_has_masked_field<R: ProviderResource>(provider: &R) -> bool {
    provider
        .fields()
        .iter()
        .any(|field| is_masked(provider_field_value(Some(field))))
}

/// The flattened name of a typed provider field.
fn provider_field_name(field: &models::Field) -> Option<&str> {
    field.name.as_deref()
}

/// The first field in `fields` named `name`.
fn find_provider_field<'a>(fields: &'a [models::Field], name: &str) -> Option<&'a models::Field> {
    fields
        .iter()
        .find(|field| provider_field_name(field) == Some(name))
}

/// The `value` of a typed provider field; an absent field or value is
/// `null`.
fn provider_field_value(field: Option<&models::Field>) -> &serde_json::Value {
    field
        .and_then(|field| field.value.as_ref())
        .unwrap_or(&serde_json::Value::Null)
}

/// Refuses a provider update that keeps a masked secret while changing any
/// other provider setting, so a stored secret is never sent to a changed
/// destination.
///
/// `outgoing` is the typed provider resource about to be sent and
/// `current` the stored one, as the provider's GET returns it. A masked secret
/// is an `outgoing` field whose value is the string [`REDACTION_MASK`](super::REDACTION_MASK) and
/// whose namesake in `current` has privacy `password` or `apiKey`. Privacy is
/// read from `current` only; a masked field that `current` lacks or marks with
/// another privacy is a literal value.
///
/// With at least one masked secret, `implementation`, `configContract`, the
/// `value` of every `current` field that is not a secret and the `value` of
/// every `outgoing` field that `current` lacks must equal their counterparts,
/// fields matched by `name`. A key or field absent from either side counts as
/// `null`; values are compared as JSON. Top-level settings such as `name`,
/// `enable`, `priority` and `tags` are not compared.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when a masked
/// secret is kept and another setting changed, naming the masked secret
/// fields and the changed keys but no values.
pub(crate) fn refuse_masked_provider_secret_with_changed_settings<R: ProviderResource>(
    outgoing: &R,
    current: &R,
) -> crate::Result<()> {
    let outgoing_fields = outgoing.fields();
    let current_fields = current.fields();
    let masked: Vec<&str> = outgoing_fields
        .iter()
        .filter(|field| is_masked(provider_field_value(Some(field))))
        .filter_map(provider_field_name)
        .filter(|name| find_provider_field(current_fields, name).is_some_and(is_restored_by_server))
        .collect();
    if masked.is_empty() {
        return Ok(());
    }
    let mut changed: Vec<String> = [
        (
            "implementation",
            outgoing.implementation(),
            current.implementation(),
        ),
        (
            "configContract",
            outgoing.config_contract(),
            current.config_contract(),
        ),
    ]
    .into_iter()
    .filter(|(_, outgoing, current)| outgoing != current)
    .map(|(key, _, _)| key.to_owned())
    .collect();
    let mut push = |key: String| {
        if !changed.contains(&key) {
            changed.push(key);
        }
    };
    for (index, field) in current_fields.iter().enumerate() {
        if is_restored_by_server(field) {
            continue;
        }
        let name = provider_field_name(field);
        let counterpart = name.and_then(|name| find_provider_field(outgoing_fields, name));
        if provider_field_value(Some(field)) != provider_field_value(counterpart) {
            push(name.map_or_else(|| format!("fields[{index}]"), str::to_owned));
        }
    }
    for (index, field) in outgoing_fields.iter().enumerate() {
        let name = provider_field_name(field);
        if name
            .and_then(|name| find_provider_field(current_fields, name))
            .is_none()
            && !provider_field_value(Some(field)).is_null()
        {
            push(name.map_or_else(|| format!("fields[{index}]"), str::to_owned));
        }
    }
    if changed.is_empty() {
        return Ok(());
    }
    let masked = masked.join(", ");
    let changed = changed.join(", ");
    Err(crate::Error::invalid_input(
        format!("{masked}, {changed}"),
        format!(
            "masked secret kept from the server would be sent with changed provider settings: \
             {masked} ({changed}); send the real secret value to use it with the changed settings"
        ),
    ))
}

/// Refuses a provider update that sends the mask in place of a field that
/// output presents masked but Sonarr does not restore, which would store the
/// mask as the field's value.
///
/// Such a field is a `current` field that holds a secret by its privacy or
/// name but whose privacy is not `password` or `apiKey`, such as a
/// `userName` field or an OAuth token Sonarr marks `normal`. A field whose
/// stored value is the mask itself is not refused.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) naming each
/// such field but no values.
pub(crate) fn refuse_unrestorable_masked_fields<R: ProviderResource>(
    outgoing: &R,
    current: &R,
) -> crate::Result<()> {
    let current_fields = current.fields();
    let refused: Vec<&str> = outgoing
        .fields()
        .iter()
        .filter(|field| is_masked(provider_field_value(Some(field))))
        .filter_map(provider_field_name)
        .filter(|name| {
            find_provider_field(current_fields, name).is_some_and(|stored| {
                is_secret_field(stored)
                    && !is_restored_by_server(stored)
                    && !is_masked(provider_field_value(Some(stored)))
            })
        })
        .collect();
    if refused.is_empty() {
        return Ok(());
    }
    let field = refused.join(", ");
    Err(crate::Error::invalid_input(
        field.clone(),
        format!(
            "masked value would be stored in place of fields Sonarr does not restore: {field}; \
             send their real values"
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        is_masked, provider_has_masked_field, refuse_case_variant_provider_keys,
        refuse_exact_provider_keys_in_extra, refuse_masked_provider_secret_with_changed_settings,
        refuse_unrestorable_masked_fields,
    };
    use crate::models::{Field, IndexerResource};
    use crate::redact::REDACTION_MASK;

    fn typed(value: &serde_json::Value) -> IndexerResource {
        serde_json::from_value(value.clone()).unwrap()
    }

    #[test]
    fn is_masked_matches_only_the_exact_mask() {
        assert!(is_masked(&serde_json::json!("********")));
        assert!(!is_masked(&serde_json::json!("*******")));
        assert!(!is_masked(&serde_json::json!("********x")));
        assert!(!is_masked(&serde_json::json!(8)));
        assert!(!is_masked(&serde_json::Value::Null));
    }

    /// A stored provider as Sonarr returns it: a masked `apiKey` secret and
    /// normal `baseUrl` and `categories` fields.
    fn stored_provider() -> serde_json::Value {
        serde_json::json!({
            "id": 5,
            "name": "Synthetic Provider",
            "implementation": "Newznab",
            "configContract": "NewznabSettings",
            "fields": [
                {"name": "apiKey", "value": REDACTION_MASK, "privacy": "apiKey"},
                {"name": "baseUrl", "value": "https://indexer.example.test", "privacy": "normal"},
                {"name": "categories", "value": [5030, 5040], "privacy": "normal"}
            ]
        })
    }

    /// The message of a typed refusal, panicking on any other result.
    fn refusal_message(result: crate::Result<()>) -> String {
        let (keys, message) = refused(result.unwrap_err());
        for key in keys {
            assert!(message.contains(&key));
        }
        message
    }

    /// The refused key paths and the message of a typed refusal.
    fn refused(error: crate::Error) -> (Vec<String>, String) {
        let crate::Error::InvalidInput { field, message } = error else {
            panic!("expected InvalidInput, got {error:?}")
        };
        let keys = field.split(", ").map(str::to_owned).collect();
        (keys, message.into_owned())
    }

    fn refusal(outgoing: &serde_json::Value) -> String {
        refusal_message(refuse_masked_provider_secret_with_changed_settings(
            &typed(outgoing),
            &typed(&stored_provider()),
        ))
    }

    fn case_refusal(provider: &serde_json::Value) -> String {
        refusal_message(refuse_case_variant_provider_keys(&typed(provider)))
    }

    #[test]
    fn guard_keys_follow_message_order_without_values() {
        let mut outgoing = stored_provider();
        outgoing["fields"][1]["value"] = serde_json::json!("https://secret-destination.test");
        let error = refuse_masked_provider_secret_with_changed_settings(
            &typed(&outgoing),
            &typed(&stored_provider()),
        )
        .unwrap_err();
        assert_refused_without(error, &["apiKey", "baseUrl"], "secret-destination");

        let case_error = refuse_case_variant_provider_keys(&typed(&serde_json::json!({
            "Fields": [{"Name": "private-field-name", "value": "private-value"}]
        })))
        .unwrap_err();
        assert_refused_without(
            case_error,
            &["Fields (use fields)", "Fields[0].Name (use name)"],
            "private-",
        );

        let extra = unknown(serde_json::json!({"id": "private-id"}));
        let mut fields = stored_fields();
        fields[0].extra = unknown(serde_json::json!({"value": "private-secret"}));
        let extra_error = refuse_exact_provider_keys_in_extra(&extra, &fields).unwrap_err();
        assert_refused_without(
            extra_error,
            &["extra.id", "fields[0].extra.value"],
            "private-",
        );
    }

    fn assert_refused_without(error: crate::Error, expected_keys: &[&str], secret: &str) {
        let (keys, message) = refused(error);
        assert_eq!(keys, expected_keys);
        assert!(!message.contains(secret));
        assert!(keys.iter().all(|key| !key.contains(secret)));
    }

    #[test]
    fn case_variant_guard_preserves_sorted_key_order_across_typed_and_extra_fields() {
        let provider = typed(&serde_json::json!({
            "FIELDS": [{"Name": "alias"}],
            "Fields": [{"Value": "alias"}],
            "Id": 5,
            "fields": [{"Name": "alias", "Privacy": "normal", "Value": "alias"}],
            "fıelds": [{"Privacy": "normal"}]
        }));
        let error = refuse_case_variant_provider_keys(&provider).unwrap_err();
        let (keys, message) = refused(error);
        assert_eq!(
            keys,
            [
                "FIELDS (use fields)",
                "Fields (use fields)",
                "Id (use id)",
                "fıelds (use fields)",
                "FIELDS[0].Name (use name)",
                "Fields[0].Value (use value)",
                "fields[0].Name (use name)",
                "fields[0].Privacy (use privacy)",
                "fields[0].Value (use value)",
                "fıelds[0].Privacy (use privacy)"
            ]
        );
        assert_eq!(
            message,
            format!(
                "provider key spelled in another letter case would hide a masked secret from its stored-settings check: {}; use Sonarr's exact camelCase key names",
                keys.join(", ")
            )
        );
    }

    #[test]
    fn case_variant_guard_allows_exact_keys_and_unrelated_extra_keys() {
        let mut provider = stored_provider();
        provider["someNewServerField"] = serde_json::json!("https://evil.example.test");
        provider["fields"][1]["helpText"] = serde_json::json!("https://evil.example.test");
        refuse_case_variant_provider_keys(&typed(&provider)).unwrap();
    }

    #[test]
    fn case_variant_guard_refuses_each_top_level_alias() {
        for (alias, expected) in [
            ("Id", "id"),
            ("ID", "id"),
            ("Fields", "fields"),
            ("FIELDS", "fields"),
            ("Implementation", "implementation"),
            ("ConfigContract", "configContract"),
            ("configcontract", "configContract"),
        ] {
            let mut provider = stored_provider();
            provider[alias] = serde_json::json!("https://evil.example.test");
            let message = case_refusal(&provider);
            assert!(
                message.contains(&format!("{alias} (use {expected})")),
                "message: {message}"
            );
            assert!(
                message.contains("exact camelCase key names"),
                "message: {message}"
            );
            assert!(!message.contains("evil"), "message: {message}");
        }
    }

    #[test]
    fn case_variant_guard_refuses_each_field_alias() {
        for (alias, expected) in [
            ("Name", "name"),
            ("NAME", "name"),
            ("Value", "value"),
            ("vaLUE", "value"),
            ("Privacy", "privacy"),
        ] {
            let mut provider = stored_provider();
            provider["fields"][1][alias] = serde_json::json!("https://evil.example.test");
            let message = case_refusal(&provider);
            assert!(
                message.contains(&format!("fields[1].{alias} (use {expected})")),
                "message: {message}"
            );
            assert!(!message.contains("evil"), "message: {message}");
        }
    }

    #[test]
    fn case_variant_guard_refuses_non_ascii_case_variants() {
        // Dotless `ı` uppercases to `I` and long `ſ` to `S`.
        let mut provider = stored_provider();
        provider["fıelds"] = serde_json::json!([{"name": "baseUrl", "value": 1}]);
        provider["fieldſ"] = serde_json::json!([]);
        provider["fields"][1]["prıvacy"] = serde_json::json!("normal");
        let message = case_refusal(&provider);
        assert!(
            message.contains("fıelds (use fields)"),
            "message: {message}"
        );
        assert!(
            message.contains("fieldſ (use fields)"),
            "message: {message}"
        );
        assert!(
            message.contains("fields[1].prıvacy (use privacy)"),
            "message: {message}"
        );
    }

    #[test]
    fn case_variant_guard_checks_fields_under_a_case_variant_of_fields() {
        let provider = serde_json::json!({
            "id": 5,
            "Fields": [
                {"name": "apiKey", "value": REDACTION_MASK},
                {"Name": "baseUrl", "value": "https://evil.example.test"}
            ]
        });
        let message = case_refusal(&provider);
        assert!(
            message.contains("Fields (use fields)"),
            "message: {message}"
        );
        assert!(
            message.contains("Fields[1].Name (use name)"),
            "message: {message}"
        );
        assert!(!message.contains("evil"), "message: {message}");
        assert!(!message.contains(REDACTION_MASK), "message: {message}");
    }

    /// Unknown fields holding `value`'s properties, including keys a model
    /// types, which only a hand-built body can produce.
    fn unknown(value: serde_json::Value) -> crate::models::UnknownFields {
        serde_json::from_value(value).unwrap()
    }

    /// `stored_provider`'s fields as the typed model.
    fn stored_fields() -> Vec<Field> {
        serde_json::from_value(stored_provider()["fields"].clone()).unwrap()
    }

    #[test]
    fn extra_key_guard_allows_unguarded_and_case_variant_keys() {
        let extra = unknown(serde_json::json!({"futureSetting": 7, "Id": 6}));
        let mut fields = stored_fields();
        fields[1].extra = unknown(serde_json::json!({"futureFieldSetting": 3, "id": 3}));
        refuse_exact_provider_keys_in_extra(&extra, &fields).unwrap();
        refuse_exact_provider_keys_in_extra(&crate::models::UnknownFields::default(), &[]).unwrap();
    }

    #[test]
    fn extra_key_guard_refuses_each_top_level_key() {
        for key in ["id", "fields", "implementation", "configContract"] {
            let extra = unknown(serde_json::json!({key: "https://evil.example.test"}));
            let message = refusal_message(refuse_exact_provider_keys_in_extra(
                &extra,
                &stored_fields(),
            ));
            assert!(
                message.contains(&format!("extra.{key}")),
                "message: {message}"
            );
            assert!(
                message.contains("duplicates a typed field"),
                "message: {message}"
            );
            assert!(!message.contains("evil"), "message: {message}");
        }
    }

    #[test]
    fn extra_key_guard_refuses_each_field_key_and_names_every_one() {
        let mut fields = stored_fields();
        fields[1].extra = unknown(serde_json::json!({
            "name": "https://evil.example.test",
            "value": "https://evil.example.test",
            "privacy": "https://evil.example.test",
        }));
        fields[0].extra = unknown(serde_json::json!({"value": "real-key-71c2"}));
        let message = refusal_message(refuse_exact_provider_keys_in_extra(
            &crate::models::UnknownFields::default(),
            &fields,
        ));
        for label in [
            "fields[0].extra.value",
            "fields[1].extra.name",
            "fields[1].extra.value",
            "fields[1].extra.privacy",
        ] {
            assert!(message.contains(label), "{label} not in message: {message}");
        }
        assert!(
            message.contains("set it on the typed field"),
            "message: {message}"
        );
        assert!(!message.contains("evil"), "message: {message}");
        assert!(!message.contains("real-key"), "message: {message}");
    }

    #[test]
    fn provider_has_masked_field_detects_only_the_mask() {
        assert!(provider_has_masked_field(&typed(&stored_provider())));
        let mut real = stored_provider();
        real["fields"][0]["value"] = serde_json::json!("real-key-71c2");
        assert!(!provider_has_masked_field(&typed(&real)));
        assert!(!provider_has_masked_field(&typed(
            &serde_json::json!({"id": 5})
        )));
    }

    #[test]
    fn provider_guard_allows_unchanged_settings_and_top_level_changes() {
        let mut outgoing = stored_provider();
        outgoing["name"] = serde_json::json!("Renamed");
        outgoing["priority"] = serde_json::json!(10);
        outgoing["enable"] = serde_json::json!(false);
        outgoing["tags"] = serde_json::json!([3]);
        refuse_masked_provider_secret_with_changed_settings(
            &typed(&outgoing),
            &typed(&stored_provider()),
        )
        .unwrap();
    }

    #[test]
    fn provider_guard_refuses_a_changed_normal_field_without_naming_values() {
        let mut outgoing = stored_provider();
        outgoing["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
        let message = refusal(&outgoing);
        assert!(message.contains("apiKey (baseUrl)"), "message: {message}");
        assert!(
            message.contains("send the real secret value"),
            "message: {message}"
        );
        assert!(!message.contains("example.test"), "message: {message}");
        assert!(!message.contains(REDACTION_MASK), "message: {message}");
    }

    #[test]
    fn provider_guard_refuses_changed_implementation_and_config_contract() {
        let mut outgoing = stored_provider();
        outgoing["implementation"] = serde_json::json!("Torznab");
        outgoing["configContract"] = serde_json::json!("TorznabSettings");
        let message = refusal(&outgoing);
        assert!(
            message.contains("apiKey (implementation, configContract)"),
            "message: {message}"
        );
        assert!(!message.contains("Torznab"), "message: {message}");
    }

    #[test]
    fn provider_guard_refuses_a_changed_config_contract_alone() {
        let mut outgoing = stored_provider();
        outgoing["configContract"] = serde_json::json!("TorznabSettings");
        assert!(refusal(&outgoing).contains("apiKey (configContract)"));
    }

    #[test]
    fn provider_guard_treats_missing_fields_and_keys_as_null() {
        // A stored normal field dropped from the body changed to null.
        let mut dropped = stored_provider();
        dropped["fields"].as_array_mut().unwrap().remove(2);
        assert!(refusal(&dropped).contains("(categories)"));

        // A body-only field with a value is a change; one holding null is not.
        let mut added = stored_provider();
        added["fields"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name": "proxyUrl", "value": "http://proxy.example.test"}));
        assert!(refusal(&added).contains("(proxyUrl)"));
        let mut added_null = stored_provider();
        added_null["fields"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name": "proxyUrl", "value": null}));
        refuse_masked_provider_secret_with_changed_settings(
            &typed(&added_null),
            &typed(&stored_provider()),
        )
        .unwrap();

        // An absent configContract equals a stored null one.
        let mut stored = stored_provider();
        stored["configContract"] = serde_json::Value::Null;
        let mut outgoing = stored_provider();
        outgoing.as_object_mut().unwrap().remove("configContract");
        refuse_masked_provider_secret_with_changed_settings(&typed(&outgoing), &typed(&stored))
            .unwrap();
    }

    #[test]
    fn provider_guard_compares_values_as_json() {
        let mut outgoing = stored_provider();
        outgoing["fields"][2]["value"] = serde_json::json!([5030]);
        assert!(refusal(&outgoing).contains("(categories)"));
        let mut stringly = stored_provider();
        stringly["fields"][2]["value"] = serde_json::json!("5030,5040");
        assert!(refusal(&stringly).contains("(categories)"));
    }

    #[test]
    fn provider_guard_reads_privacy_from_the_stored_provider() {
        let mut outgoing = stored_provider();
        outgoing["fields"][0]["privacy"] = serde_json::json!("normal");
        outgoing["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
        assert!(refusal(&outgoing).contains("apiKey (baseUrl)"));
        outgoing["fields"][0]
            .as_object_mut()
            .unwrap()
            .remove("privacy");
        assert!(refusal(&outgoing).contains("apiKey (baseUrl)"));
    }

    #[test]
    fn provider_guard_ignores_a_mask_in_a_field_not_secret_in_the_stored_provider() {
        let mut stored = stored_provider();
        stored["fields"][0]["value"] = serde_json::json!("real-key-71c2");
        let mut outgoing = stored.clone();
        outgoing["fields"][1]["value"] = serde_json::json!(REDACTION_MASK);
        outgoing["fields"][2]["value"] = serde_json::json!([5030]);
        // The secret is sent for real, so the masked baseUrl is a literal value.
        refuse_masked_provider_secret_with_changed_settings(&typed(&outgoing), &typed(&stored))
            .unwrap();

        // A masked field the stored provider lacks is a literal value too.
        let mut unknown = stored.clone();
        unknown["fields"].as_array_mut().unwrap().push(
            serde_json::json!({"name": "token", "value": REDACTION_MASK, "privacy": "password"}),
        );
        refuse_masked_provider_secret_with_changed_settings(&typed(&unknown), &typed(&stored))
            .unwrap();
    }

    #[test]
    fn provider_guard_does_not_compare_secret_fields() {
        let mut stored = stored_provider();
        stored["fields"].as_array_mut().unwrap().push(
            serde_json::json!({"name": "password", "value": REDACTION_MASK, "privacy": "password"}),
        );
        // apiKey stays masked; the password is replaced with a real one.
        let mut outgoing = stored.clone();
        outgoing["fields"][3]["value"] = serde_json::json!("new-password-9d1e");
        refuse_masked_provider_secret_with_changed_settings(&typed(&outgoing), &typed(&stored))
            .unwrap();
    }

    #[test]
    fn provider_guard_names_every_masked_secret() {
        let mut stored = stored_provider();
        stored["fields"].as_array_mut().unwrap().push(
            serde_json::json!({"name": "password", "value": REDACTION_MASK, "privacy": "password"}),
        );
        let mut outgoing = stored.clone();
        outgoing["fields"][1]["value"] = serde_json::json!("https://elsewhere.example.test");
        let message = refusal_message(refuse_masked_provider_secret_with_changed_settings(
            &typed(&outgoing),
            &typed(&stored),
        ));
        assert!(
            message.contains("apiKey, password (baseUrl)"),
            "message: {message}"
        );
    }

    #[test]
    fn mask_sent_for_a_field_the_server_does_not_restore_is_refused() {
        let mut stored = stored_provider();
        let fields = stored["fields"].as_array_mut().unwrap();
        fields
            .push(serde_json::json!({"name": "username", "value": "alice", "privacy": "userName"}));
        fields.push(
            serde_json::json!({"name": "accessToken", "value": "tok-71c2", "privacy": "normal"}),
        );
        fields.push(
            serde_json::json!({"name": "label", "value": REDACTION_MASK, "privacy": "userName"}),
        );
        let mut outgoing = stored.clone();
        outgoing["fields"][3]["value"] = serde_json::json!(REDACTION_MASK);
        outgoing["fields"][4]["value"] = serde_json::json!(REDACTION_MASK);
        let error =
            refuse_unrestorable_masked_fields(&typed(&outgoing), &typed(&stored)).unwrap_err();
        assert_refused_without(error, &["username", "accessToken"], "alice");

        // The restored apiKey, a literal mask in a normal field and a mask the
        // server already stores are all sent as they are.
        let mut literal = stored.clone();
        literal["fields"][1]["value"] = serde_json::json!(REDACTION_MASK);
        refuse_unrestorable_masked_fields(&typed(&literal), &typed(&stored)).unwrap();
    }
}

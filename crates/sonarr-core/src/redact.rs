//! Redacts credentials from data before it is presented.
//!
//! [`Redacted`](crate::redact::Redacted) is the only way to build
//! presentable output: it serializes a value once and masks every credential
//! in it by one ruleset. Values under
//! sensitive keys in any spelling (`apiKey`, `api_key`, `api%5Fkey`,
//! `X-Api-Key`, `password`, `token`, `secret`, `Authorization`, `Cookie`, …),
//! provider `fields[]` values whose privacy is not `normal` or whose name is
//! a sensitive key, URL user information, sensitive query values, key-like
//! path segments (`/api/<key>/`, `/rss/<passkey>`, `/passkey/<key>/`),
//! credential headers in free text, and the literal configured API key all
//! become [`REDACTION_MASK`](crate::redact::REDACTION_MASK).
//! [`redact_text`](crate::redact::redact_text) applies the free-text rules to
//! one string and [`Secrets::redact_text`](crate::redact::Secrets::redact_text)
//! adds the literal secrets.
//!
//! Core's own typed methods return resources unredacted, so callers can
//! update and resubmit provider configuration without losing secret values.
//! Provider writes refuse a body that would send a mask back where Sonarr
//! would store it as data.

mod free_text;
mod json;
mod keys;
mod mask;
mod redacted;
mod secret_properties;
mod secrets;
mod url;
mod write_guard;

pub use free_text::redact_text;
pub(crate) use json::{fmt_redacted, redact_json};
pub use keys::is_sensitive_key;
pub use mask::{REDACTION_MASK, is_masked};
pub use redacted::Redacted;
pub use secrets::Secrets;
pub(crate) use write_guard::{
    provider_has_masked_field, refuse_case_variant_provider_keys,
    refuse_exact_provider_keys_in_extra, refuse_masked_provider_secret_with_changed_settings,
    refuse_unrestorable_masked_fields,
};

//! Error mapping and request guards shared by the client's methods.

use std::fmt::Display;

use crate::redact::{REDACTION_MASK, is_masked};
use crate::{Error, Result, models};

/// Attributes only a real HTTP 404 to the resource addressed by this method.
pub(crate) fn resource_not_found(error: Error, kind: &'static str, id: &impl Display) -> Error {
    if let Error::Api(api) = &error
        && api.status() == 404
    {
        return Error::NotFound {
            kind,
            id: id.to_string(),
        };
    }
    error
}

/// Resolves a resource id for an update `PUT`/`set`, rejecting an absent id before
/// any request. A `PUT` cannot target a resource without its id. The
/// get-edit-update round trip always carries the id, so this only fires on a
/// hand-built body that omitted it. `kind` names the resource for the message.
pub(crate) fn require_id<T>(id: Option<T>, kind: &str) -> Result<T> {
    id.ok_or_else(|| {
        Error::invalid_input("id", format!("{kind} has no id; cannot target the update"))
    })
}

/// Rejects a provider create whose `fields[]` still hold the redaction mask,
/// before any request. On update Sonarr restores a masked secret from the
/// stored definition, but a create has nothing stored, so the mask would be
/// saved as the secret itself. `kind` names the provider for the message;
/// each masked field is named by its `name`, or by its index when unnamed.
pub(crate) fn reject_masked_fields(kind: &str, fields: Option<&[models::Field]>) -> Result<()> {
    let masked: Vec<String> = fields
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter(|(_, field)| field.value.as_ref().is_some_and(is_masked))
        .map(|(index, field)| match field.name.as_deref() {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => format!("fields[{index}]"),
        })
        .collect();
    if masked.is_empty() {
        return Ok(());
    }
    let field = masked.join(", ");
    Err(Error::invalid_input(
        field.clone(),
        format!(
            "cannot create {kind}: redaction mask \"{REDACTION_MASK}\" in field(s) {field}; \
             a masked value cannot be created, copy the real secret in"
        ),
    ))
}

//! Error mapping and request guards shared by the client's methods.

use std::fmt::Display;

use crate::{Error, Result};

/// Attributes only a real HTTP 404 to the resource addressed by this method.
pub(crate) fn resource_not_found(error: Error, kind: &'static str, id: &impl Display) -> Error {
    if let Error::Api(response) = error {
        if response.status() != 404 {
            return Error::Api(response);
        }
        return Error::NotFound {
            kind,
            id: id.to_string(),
            response: Some(response),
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

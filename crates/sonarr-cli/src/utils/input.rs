//! Shared input helper for CLI write commands: read a JSON document from a file
//! path (or stdin when the path is `-`) and deserialize it into a typed value.

use std::io::Read;

use serde::de::DeserializeOwned;

use crate::error::{CliError, Result};

/// How an error names `source`: `stdin` for `-`, otherwise the file.
pub(crate) fn source_name(source: &str) -> String {
    if source == "-" {
        "stdin".to_owned()
    } else {
        format!("file '{source}'")
    }
}

/// Reads a complete JSON document from `source` (a file path, or `-` for
/// `stdin`) and deserializes it into `T`, which an error names as `what`
/// (`series JSON`). Strict typed parsing fails fast on malformed or partial
/// JSON before any network call.
pub(crate) fn read_json<T: DeserializeOwned>(
    source: &str,
    what: &str,
    stdin: &mut dyn Read,
) -> Result<T> {
    let raw = if source == "-" {
        let mut buf = String::new();
        stdin
            .read_to_string(&mut buf)
            .map_err(|error| CliError::input(source_name(source), error))?;
        buf
    } else {
        std::fs::read_to_string(source)
            .map_err(|error| CliError::input(source_name(source), error))?
    };
    serde_json::from_str(&raw)
        .map_err(|error| CliError::input(source_name(source), format!("invalid {what}: {error}")))
}

//! The trait an operation implements to be served as an MCP tool.

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::Operation;

/// An operation the MCP server exposes as a tool.
pub trait McpOperation: Operation {
    /// The tool's JSON arguments; [`NoArgs`] for a tool without input.
    type Args: DeserializeOwned + JsonSchema + Send + 'static;
    /// Adapter-only input that shapes the result, such as `verbose`.
    type Shape: Send + 'static;
    /// The structured tool result; its schema is the tool's output schema.
    type Result: Serialize + JsonSchema + 'static;

    /// Checks the arguments and splits them into the operation's parameters
    /// and the result's shape, before any request is sent.
    ///
    /// # Errors
    ///
    /// Returns [`Invalid`] for arguments that decode but do not describe a
    /// valid request.
    fn params(args: Self::Args) -> Result<(Self::Params, Self::Shape), Invalid>;

    /// Shapes the operation's output into the tool result.
    fn result(output: Self::Output, shape: Self::Shape) -> Self::Result;
}

/// Arguments of a tool without input: only the empty object decodes.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

/// Why decoded arguments describe no valid request.
///
/// The message names the argument and never quotes a submitted value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid(pub String);

impl Invalid {
    /// A refusal with `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<sonarr_core::Error> for Invalid {
    fn from(error: sonarr_core::Error) -> Self {
        if let sonarr_core::Error::InvalidInput { message, .. } = error {
            Self(message.into_owned())
        } else {
            Self(error.public_message().into_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Invalid;

    #[test]
    fn a_core_refusal_keeps_its_message_and_other_errors_their_public_text() {
        let refused = sonarr_core::Error::InvalidInput {
            field: "ids".into(),
            message: "ids must contain at least one id".into(),
        };
        assert_eq!(
            Invalid::from(refused).to_string(),
            "ids must contain at least one id"
        );
        let other = sonarr_core::Error::Authentication;
        let public = other.public_message().into_owned();
        assert_eq!(Invalid::from(other), Invalid::new(public));
    }
}

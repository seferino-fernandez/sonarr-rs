//! The tool error and the redacted success output every tool returns.

mod error;
mod output;

pub(crate) use error::ToolError;
pub(crate) use output::ToolOutput;

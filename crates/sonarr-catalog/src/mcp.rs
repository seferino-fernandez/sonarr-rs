//! The MCP face of an operation: its typed tool arguments, how they become
//! the operation's parameters, and the typed result the tool returns.
//!
//! Every argument type rejects unknown keys, and every check that needs no
//! request runs in [`McpOperation::params`], so a malformed call is refused
//! before anything reaches Sonarr. Results are compact summaries unless the
//! caller asks for `verbose` records; each result type's schema is the
//! tool's output schema.

mod faces;
mod input;
mod kinds;
mod operation;
mod output;
mod paging;
mod params;
pub mod summaries;

pub use crate::items::Items;
pub use kinds::{BulkProviderKindArg, LogSource, ProviderKindArg, SettingsSection};
pub use operation::{Invalid, McpOperation, NoArgs};
pub use output::{Projection, Receipt, Record};
pub use paging::{Page, PageSize};
pub use params::{IdParams, ResourceParams, VerboseParams};

//! MCP tools for the Sonarr API, one per catalogue operation with an MCP
//! face.

mod arguments;
mod budget;
mod catalogue;
mod confirm;
mod handler;
mod pipeline;
mod schema;
mod server;
#[cfg(test)]
mod test_support;
mod types;

pub use handler::AppTools;

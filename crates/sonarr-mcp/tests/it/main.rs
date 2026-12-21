//! The MCP server, driven in-process over JSON-RPC against an in-memory Sonarr.

mod arguments;
mod binary;
mod common;
mod confirm;
mod coverage;
mod envelopes;
mod listing;
mod read_only;
mod results;
mod stdio;

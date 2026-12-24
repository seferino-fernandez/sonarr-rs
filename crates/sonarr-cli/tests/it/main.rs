//! In-process tests of the `sonarr` command tree.

mod activity;
mod automation;
mod binary;
mod common;
mod confirm;
mod globals;
mod in_process;
mod passthrough;
mod profiles;
mod providers;
mod receipts;
mod render;
mod streams;
mod structure;
mod system;
#[cfg(feature = "v5")]
mod v5;

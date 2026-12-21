#![doc = include_str!("../README.md")]

mod app;
mod cli;
mod commands;
mod error;
mod logging;
mod output;
mod streams;
mod tree;
mod utils;

pub use app::{command, run, run_with_client, run_with_env};
pub use error::CliError;
#[doc(hidden)]
pub use streams::Stdio;
pub use streams::{Input, Output, Terminal};

//! Output formatting helpers for the `sonarr` CLI.

mod cells;
mod csv;
pub(crate) mod detail;
pub(crate) mod format;
mod out;
pub(crate) mod outcome;
mod output_format;
pub(crate) mod receipt;
mod render;
mod table;
mod visible;

pub(crate) use cells::{bool_label, card_value, csv_value, flag, flat, opt};
pub(crate) use out::{Out, TableWidth, use_color};
pub(crate) use outcome::Outcome;
pub(crate) use output_format::OutputFormat;
pub(crate) use render::{Detail, Object, Paged, Render, emit, write_json};
use table::build_table;
pub(crate) use table::paging_footer;
pub(crate) use visible::visible;

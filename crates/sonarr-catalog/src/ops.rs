//! The operations, one module per CLI group.

#[macro_use]
mod macros;
mod page;

pub mod auto_tagging;
pub mod backups;
pub mod blocklist;
pub mod calendar;
pub mod commands;
pub mod custom_formats;
pub mod delay_profiles;
pub mod episode_files;
pub mod episodes;
pub mod history;
pub mod import_list_exclusions;
pub mod indexer_flags;
pub mod language_profiles;
pub mod languages;
pub mod logs;
pub mod manual_import;
pub mod providers;
pub mod quality_definitions;
pub mod quality_profiles;
pub mod queue;
pub mod release_profiles;
pub mod releases;
pub mod remote_path_mappings;
pub mod root_folders;
pub mod series;
pub mod settings;
#[cfg(feature = "v5")]
pub mod statistics;
pub mod system;
pub mod tags;
pub mod wanted;

pub use page::Page;

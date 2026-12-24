//! Integration tests for the Sonarr client.

mod api_info;
mod auto_tagging;
mod bulk_update;
mod command_run;
mod command_wait;
mod common;
mod custom_format_bulk;
mod debug_output;
mod endpoints;
mod enum_canonical;
mod enum_fallback;
mod episode_file_edit;
mod episode_monitoring;
mod health;
mod ids;
mod import_lists;
mod in_memory;
mod manual_import;
mod model_extra;
mod model_refresh;
mod parse;
mod provider_test_json;
mod provider_writes;
mod providers;
mod query_passthrough;
mod raw_request;
mod reference_lists;
mod rename_preview;
mod requests;
mod resource_handles;
mod series_history;
mod system_backup;
mod transport;
mod typed_errors;
#[cfg(feature = "v5")]
mod v5_capabilities;

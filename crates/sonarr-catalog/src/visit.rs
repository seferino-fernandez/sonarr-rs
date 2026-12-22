//! The one list of operations, walked by both adapters.

use sonarr_core::client::{providers as kinds, settings as sections};

use crate::Operation;
#[cfg(feature = "mcp")]
use crate::mcp::McpOperation;
use crate::ops::{
    auto_tagging, backups, blocklist, calendar, commands, custom_formats, delay_profiles,
    episode_files, episodes, history, import_list_exclusions, indexer_flags, language_profiles,
    languages, logs, manual_import, providers, quality_definitions, quality_profiles, queue,
    release_profiles, releases, remote_path_mappings, root_folders, series, settings, system, tags,
    wanted,
};

/// Receives every operation of the catalogue, in [`visit`] order.
pub trait Visitor {
    /// Called once per operation.
    fn operation<O: Operation>(&mut self);

    /// Called once per operation with an MCP tool, right after
    /// [`Visitor::operation`].
    #[cfg(feature = "mcp")]
    fn tool<O: McpOperation>(&mut self) {}
}

/// An operation with an MCP tool: one that implements [`McpOperation`] when
/// the `mcp` feature is on.
#[cfg(feature = "mcp")]
trait Tool: McpOperation {}

#[cfg(feature = "mcp")]
impl<O: McpOperation> Tool for O {}

/// An operation with an MCP tool: one that implements [`McpOperation`] when
/// the `mcp` feature is on.
#[cfg(not(feature = "mcp"))]
trait Tool: Operation {}

#[cfg(not(feature = "mcp"))]
impl<O: Operation> Tool for O {}

/// Visits an operation the MCP server exposes, and the CLI too when it has a
/// CLI face.
fn tool<O: Tool>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    #[cfg(feature = "mcp")]
    visitor.tool::<O>();
}

/// Walks the whole catalogue.
///
/// Operations arrive group by group, and within a group in the order the CLI
/// lists them. Operations that need Sonarr v5 are listed only with the `v5`
/// feature.
pub fn visit(visitor: &mut impl Visitor) {
    library(visitor);
    system(visitor);
    profiles(visitor);
    activity(visitor);

    provider_family::<kinds::Indexer>(visitor);
    provider_family::<kinds::DownloadClient>(visitor);
    provider_family::<kinds::Notification>(visitor);
    provider_family::<kinds::ImportList>(visitor);
    provider_family::<kinds::Metadata>(visitor);
    any_provider(visitor);

    library_settings(visitor);
}

fn library(visitor: &mut impl Visitor) {
    tool::<calendar::List>(visitor);

    visitor.operation::<series::List>();
    tool::<series::ListPage>(visitor);
    tool::<series::Get>(visitor);
    tool::<series::Lookup>(visitor);
    tool::<series::Add>(visitor);
    tool::<series::Update>(visitor);
    tool::<series::SetMonitored>(visitor);
    tool::<series::SeasonPass>(visitor);
    #[cfg(feature = "v5")]
    tool::<series::UpdateSeason>(visitor);
    tool::<series::Delete>(visitor);
    tool::<series::BulkEdit>(visitor);
    tool::<series::BulkDelete>(visitor);
    tool::<series::RenamePreview>(visitor);

    tool::<episodes::List>(visitor);
    tool::<episodes::Get>(visitor);
    tool::<episodes::SetMonitored>(visitor);

    tool::<episode_files::List>(visitor);
    tool::<episode_files::Get>(visitor);
    tool::<episode_files::Update>(visitor);
    tool::<episode_files::BulkUpdate>(visitor);
    tool::<episode_files::Delete>(visitor);
    tool::<episode_files::BulkDelete>(visitor);
}

fn system(visitor: &mut impl Visitor) {
    tool::<system::Status>(visitor);
    tool::<system::ApiInfo>(visitor);
    tool::<system::Health>(visitor);
    tool::<system::DiskSpace>(visitor);
    tool::<system::Restart>(visitor);
    tool::<system::Shutdown>(visitor);
    tool::<system::Tasks>(visitor);
    tool::<system::Task>(visitor);

    tool::<logs::List>(visitor);
    tool::<logs::SourceFiles>(visitor);
    tool::<logs::SourceFile>(visitor);
}

fn profiles(visitor: &mut impl Visitor) {
    tool::<quality_profiles::List>(visitor);
    tool::<quality_profiles::Get>(visitor);
    tool::<quality_profiles::Create>(visitor);
    tool::<quality_profiles::Update>(visitor);
    tool::<quality_profiles::Delete>(visitor);
    tool::<quality_profiles::Schema>(visitor);

    tool::<language_profiles::List>(visitor);
    visitor.operation::<language_profiles::Get>();

    tool::<root_folders::List>(visitor);
    tool::<root_folders::Get>(visitor);
    tool::<root_folders::Create>(visitor);
    tool::<root_folders::Delete>(visitor);

    tool::<tags::List>(visitor);
    tool::<tags::Get>(visitor);
    tool::<tags::Create>(visitor);
    tool::<tags::Delete>(visitor);
    tool::<tags::Details>(visitor);
    tool::<tags::Detail>(visitor);
    tool::<tags::Update>(visitor);

    tool::<backups::List>(visitor);
    tool::<backups::Delete>(visitor);
    tool::<backups::Restore>(visitor);

    tool::<system::Updates>(visitor);
    tool::<languages::List>(visitor);
    tool::<indexer_flags::List>(visitor);
}

fn activity(visitor: &mut impl Visitor) {
    tool::<wanted::Missing>(visitor);
    tool::<wanted::Cutoff>(visitor);

    tool::<queue::List>(visitor);
    tool::<queue::Status>(visitor);
    visitor.operation::<queue::Get>();
    tool::<queue::Grab>(visitor);
    tool::<queue::BulkGrab>(visitor);
    tool::<queue::Remove>(visitor);
    tool::<queue::BulkRemove>(visitor);

    tool::<history::List>(visitor);
    tool::<history::Series>(visitor);
    #[cfg(feature = "v5")]
    tool::<history::Season>(visitor);
    #[cfg(feature = "v5")]
    tool::<history::Episode>(visitor);
    tool::<history::Retry>(visitor);

    #[cfg(feature = "v5")]
    tool::<crate::ops::statistics::Get>(visitor);

    tool::<blocklist::List>(visitor);
    tool::<blocklist::Remove>(visitor);
    tool::<blocklist::Clear>(visitor);

    tool::<commands::List>(visitor);
    tool::<commands::Get>(visitor);
    tool::<commands::Cancel>(visitor);
    tool::<commands::SeriesSearch>(visitor);
    tool::<commands::EpisodeSearch>(visitor);
    tool::<commands::SeasonSearch>(visitor);
    tool::<commands::MissingSearch>(visitor);
    tool::<commands::CutoffSearch>(visitor);
    tool::<commands::Refresh>(visitor);
    tool::<commands::Rescan>(visitor);
    tool::<commands::RssSync>(visitor);
    tool::<commands::Rename>(visitor);
    tool::<commands::Run>(visitor);

    tool::<releases::Search>(visitor);
    #[cfg(feature = "v5")]
    tool::<releases::Decisions>(visitor);
    tool::<releases::Grab>(visitor);
    tool::<releases::Parse>(visitor);

    tool::<manual_import::List>(visitor);
    tool::<manual_import::Reprocess>(visitor);
    tool::<manual_import::Commit>(visitor);
}

/// The shared operations of provider kind `K`, with the bulk ones when the
/// kind has them, in the CLI's order.
fn provider_family<K: ProviderFamily>(visitor: &mut impl Visitor) {
    visitor.operation::<providers::List<K>>();
    visitor.operation::<providers::Get<K>>();
    visitor.operation::<providers::Schema<K>>();
    visitor.operation::<providers::Create<K>>();
    visitor.operation::<providers::Update<K>>();
    K::bulk(visitor);
    visitor.operation::<providers::Test<K>>();
    visitor.operation::<providers::TestAll<K>>();
    visitor.operation::<providers::Delete<K>>();
}

/// Visits a provider kind's bulk operations, when it has them.
trait ProviderFamily: providers::Family {
    fn bulk(visitor: &mut impl Visitor);
}

macro_rules! provider_family {
    (bulk: $($bulk:ident),*; single: $($single:ident),*) => {
        $(impl ProviderFamily for kinds::$bulk {
            fn bulk(visitor: &mut impl Visitor) {
                visitor.operation::<providers::BulkEdit<Self>>();
                visitor.operation::<providers::BulkDelete<Self>>();
            }
        })*
        $(impl ProviderFamily for kinds::$single {
            fn bulk(_: &mut impl Visitor) {}
        })*
    };
}

provider_family!(bulk: Indexer, DownloadClient, ImportList; single: Notification, Metadata);

fn library_settings(visitor: &mut impl Visitor) {
    tool::<import_list_exclusions::List>(visitor);
    tool::<import_list_exclusions::Get>(visitor);
    tool::<import_list_exclusions::Create>(visitor);
    tool::<import_list_exclusions::Update>(visitor);
    tool::<import_list_exclusions::Delete>(visitor);
    tool::<import_list_exclusions::BulkDelete>(visitor);

    tool::<custom_formats::List>(visitor);
    tool::<custom_formats::Get>(visitor);
    tool::<custom_formats::Schema>(visitor);
    tool::<custom_formats::Create>(visitor);
    tool::<custom_formats::Update>(visitor);
    tool::<custom_formats::Delete>(visitor);
    tool::<custom_formats::BulkEdit>(visitor);
    tool::<custom_formats::BulkDelete>(visitor);

    tool::<auto_tagging::List>(visitor);
    tool::<auto_tagging::Get>(visitor);
    tool::<auto_tagging::Schema>(visitor);
    tool::<auto_tagging::Create>(visitor);
    tool::<auto_tagging::Update>(visitor);
    tool::<auto_tagging::Delete>(visitor);

    tool::<remote_path_mappings::List>(visitor);
    tool::<remote_path_mappings::Get>(visitor);
    tool::<remote_path_mappings::Create>(visitor);
    tool::<remote_path_mappings::Update>(visitor);
    tool::<remote_path_mappings::Delete>(visitor);

    settings_section::<sections::Naming>(visitor);
    tool::<settings::NamingExamples>(visitor);
    settings_section::<sections::MediaManagement>(visitor);
    settings_section::<sections::Indexer>(visitor);
    settings_section::<sections::DownloadClient>(visitor);
    settings_section::<sections::ImportList>(visitor);
    tool::<settings::AnySection<settings::any::Get>>(visitor);
    tool::<settings::AnySection<settings::any::Update>>(visitor);

    tool::<delay_profiles::List>(visitor);
    tool::<delay_profiles::Get>(visitor);
    tool::<delay_profiles::Create>(visitor);
    tool::<delay_profiles::Update>(visitor);
    tool::<delay_profiles::Delete>(visitor);
    tool::<delay_profiles::Reorder>(visitor);

    tool::<release_profiles::List>(visitor);
    tool::<release_profiles::Get>(visitor);
    tool::<release_profiles::Create>(visitor);
    tool::<release_profiles::Update>(visitor);
    tool::<release_profiles::Delete>(visitor);

    tool::<quality_definitions::List>(visitor);
    tool::<quality_definitions::Get>(visitor);
    tool::<quality_definitions::Update>(visitor);
    tool::<quality_definitions::BulkUpdate>(visitor);
    tool::<quality_definitions::Limits>(visitor);
}

/// The provider operations across every kind, one MCP tool each.
fn any_provider(visitor: &mut impl Visitor) {
    use providers::{AnyBulkKind, AnyKind, any};

    tool::<AnyKind<any::List>>(visitor);
    tool::<AnyKind<any::Get>>(visitor);
    tool::<AnyKind<any::Schema>>(visitor);
    tool::<AnyKind<any::Create>>(visitor);
    tool::<AnyKind<any::Update>>(visitor);
    tool::<AnyBulkKind<any::BulkEdit>>(visitor);
    tool::<AnyBulkKind<any::BulkDelete>>(visitor);
    tool::<AnyKind<any::Test>>(visitor);
    tool::<AnyKind<any::TestAll>>(visitor);
    tool::<AnyKind<any::Delete>>(visitor);
}

fn settings_section<S: settings::Section>(visitor: &mut impl Visitor) {
    visitor.operation::<settings::Get<S>>();
    visitor.operation::<settings::Update<S>>();
}

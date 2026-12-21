//! Shared provider input, dispatch, redaction and rendering.

mod dispatch;
mod downloadclient;
mod import_list;
mod indexer;
mod macros;
mod metadata;
mod notification;
mod render;

pub(crate) use dispatch::{
    BulkArgs, BulkRequest, CliBulkProvider, CliProvider, Input, Operation, ProviderCommand,
    Request, prepare, run,
};
pub(crate) use downloadclient::DownloadClientCommand;
pub(crate) use import_list::ImportListCommand;
pub(crate) use indexer::IndexerCommand;
pub(crate) use metadata::MetadataCommand;
pub(crate) use notification::NotificationCommand;

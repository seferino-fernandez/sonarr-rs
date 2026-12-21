//! `Debug` for the models that can carry credentials.

use super::{
    DownloadClientResource, Field, HostConfigResource, ImportListResource, IndexerResource,
    MetadataResource, NotificationResource,
};

/// Implements `Debug` for each model as its JSON with every secret masked,
/// so a credential never reaches a log through `{:?}`.
macro_rules! redacted_debug {
    ($($model:ident),+ $(,)?) => {$(
        impl std::fmt::Debug for $model {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                crate::redact::fmt_redacted(stringify!($model), self, formatter)
            }
        }
    )+};
}

redacted_debug!(
    DownloadClientResource,
    Field,
    HostConfigResource,
    ImportListResource,
    IndexerResource,
    MetadataResource,
    NotificationResource,
);

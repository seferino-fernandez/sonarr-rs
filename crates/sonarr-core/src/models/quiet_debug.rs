//! `Debug` for the models whose values can be credentials.

#[cfg(feature = "v5")]
use super::v5::ReleaseInfoResource;
use super::{Field, HistoryResource, HostConfigResource, ReleaseResource};

/// Implements `Debug` for each model as the listed fields followed by `..`,
/// so a value that can be a credential, such as a provider field's or a
/// download URL, never reaches a log through `{:?}`. The data itself is
/// unchanged: read the fields or serialize the model to see all of it.
macro_rules! quiet_debug {
    ($($model:ident { $($field:ident),+ $(,)? })+) => {$(
        impl std::fmt::Debug for $model {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter
                    .debug_struct(stringify!($model))
                    $(.field(stringify!($field), &self.$field))+
                    .finish_non_exhaustive()
            }
        }
    )+};
}

quiet_debug! {
    Field { name, privacy }
    HistoryResource { id, series_id, episode_id, source_title, event_type, date }
    HostConfigResource { id, instance_name, bind_address, port }
    ReleaseResource { id, indexer_id, indexer, title, protocol }
}

#[cfg(feature = "v5")]
quiet_debug! {
    ReleaseInfoResource { indexer_id, indexer, title, protocol }
}

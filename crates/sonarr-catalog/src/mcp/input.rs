//! Enum arguments restricted to the values a request may carry.
//!
//! Open core enums keep a future Sonarr value in `Other`, and some closed
//! ones hold sentinels their schemas leave out; an argument must be neither.

use serde::de::IntoDeserializer;
use serde::{Deserialize, Deserializer};
use sonarr_core::models::{
    ApplyTags, DownloadProtocol, EpisodeHistoryEventType, ImportMode, MonitorTypes,
    NewItemMonitorTypes, QueueStatus, SeriesTypes, SortDirection,
};

/// An enum whose request values are a subset of what it decodes.
pub(super) trait InputEnum: Sized {
    /// The values a request may carry, as its schema lists them.
    const EXPECTED: &'static [&'static str];

    /// Whether this value may be sent.
    fn is_input(&self) -> bool;
}

macro_rules! input_enum {
    ($ty:ident, [$($wire:literal),+ $(,)?] $(, $excluded:ident)*) => {
        impl InputEnum for $ty {
            const EXPECTED: &'static [&'static str] = &[$($wire),+];

            fn is_input(&self) -> bool {
                !matches!(self, Self::Other(_) $(| Self::$excluded)*)
            }
        }
    };
    (closed $ty:ident, [$($wire:literal),+ $(,)?] $(, $excluded:ident)*) => {
        impl InputEnum for $ty {
            const EXPECTED: &'static [&'static str] = &[$($wire),+];

            fn is_input(&self) -> bool {
                true $(&& !matches!(self, Self::$excluded))*
            }
        }
    };
}

input_enum!(DownloadProtocol, ["unknown", "usenet", "torrent"]);
input_enum!(
    QueueStatus,
    [
        "unknown",
        "queued",
        "paused",
        "downloading",
        "completed",
        "failed",
        "warning",
        "delay",
        "downloadClientUnavailable",
        "fallback",
    ]
);
input_enum!(
    EpisodeHistoryEventType,
    [
        "unknown",
        "grabbed",
        "seriesFolderImported",
        "downloadFolderImported",
        "downloadFailed",
        "episodeFileDeleted",
        "episodeFileRenamed",
        "downloadIgnored",
    ]
);
input_enum!(closed ImportMode, ["auto", "move", "copy"]);
input_enum!(NewItemMonitorTypes, ["all", "none"]);
input_enum!(SeriesTypes, ["standard", "daily", "anime"]);
input_enum!(closed ApplyTags, ["add", "remove", "replace"]);
input_enum!(
    closed SortDirection,
    ["ascending", "descending", "asc", "desc"],
    Default
);
input_enum!(
    MonitorTypes,
    [
        "all",
        "future",
        "missing",
        "existing",
        "firstSeason",
        "lastSeason",
        "pilot",
        "recent",
        "monitorSpecials",
        "unmonitorSpecials",
        "none",
        "skip",
    ],
    Unknown,
    LatestSeason
);

struct Input<T>(T);

impl<'de, T: Deserialize<'de> + InputEnum> Deserialize<'de> for Input<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        // A closed enum's own error lists every wire value, sentinels
        // included, so both refusals report the advertised values instead.
        match T::deserialize(IntoDeserializer::<D::Error>::into_deserializer(raw.clone())) {
            Ok(value) if value.is_input() => Ok(Self(value)),
            Ok(_) | Err(_) => Err(serde::de::Error::unknown_variant(&raw, T::EXPECTED)),
        }
    }
}

/// Decodes one request value.
pub(super) fn value<'de, D: Deserializer<'de>, T: Deserialize<'de> + InputEnum>(
    deserializer: D,
) -> Result<T, D::Error> {
    Input::<T>::deserialize(deserializer).map(|input| input.0)
}

/// Decodes an optional request value.
pub(super) fn option<'de, D: Deserializer<'de>, T: Deserialize<'de> + InputEnum>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<Input<T>>::deserialize(deserializer).map(|input| input.map(|input| input.0))
}

/// Decodes a list of request values.
pub(super) fn list<'de, D: Deserializer<'de>, T: Deserialize<'de> + InputEnum>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    Vec::<Input<T>>::deserialize(deserializer)
        .map(|input| input.into_iter().map(|input| input.0).collect())
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;
    use sonarr_core::models::{MonitorTypes, QueueStatus, SortDirection};

    #[derive(Debug, Deserialize)]
    struct Args {
        #[serde(default, deserialize_with = "super::option")]
        monitor: Option<MonitorTypes>,
        #[serde(default, deserialize_with = "super::list")]
        status: Vec<QueueStatus>,
        #[serde(default, deserialize_with = "super::option")]
        sort_direction: Option<SortDirection>,
    }

    fn refusal(args: serde_json::Value) -> String {
        serde_json::from_value::<Args>(args)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn advertised_values_decode() {
        let args: Args = serde_json::from_value(json!({
            "monitor": "firstSeason", "status": ["queued", "delay"], "sort_direction": "desc"
        }))
        .unwrap();
        assert_eq!(args.monitor, Some(MonitorTypes::FirstSeason));
        assert_eq!(args.status, [QueueStatus::Queued, QueueStatus::Delay]);
        assert_eq!(args.sort_direction, Some(SortDirection::Descending));
    }

    #[test]
    fn future_values_and_sentinels_are_refused_with_the_advertised_values() {
        assert!(refusal(json!({"monitor": "latestSeason"})).contains("`firstSeason`"));
        assert!(refusal(json!({"monitor": "unknown"})).starts_with("unknown variant"));
        assert!(refusal(json!({"status": ["SENTINEL"]})).contains("`downloadClientUnavailable`"));
        assert!(refusal(json!({"sort_direction": "default"})).contains("`ascending`"));
    }
}

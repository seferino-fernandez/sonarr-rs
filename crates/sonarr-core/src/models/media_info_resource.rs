//! Technical details extracted from a media file.

use crate::models;
use serde::{Deserialize, Serialize};

/// Technical details extracted from a media file (audio/video codecs,
/// streams, resolution, and similar).
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoResource {
    /// Sonarr's database id for the media info entry.
    pub id: Option<i32>,
    /// The audio stream's bitrate.
    pub audio_bitrate: Option<i64>,
    /// The number of audio channels.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub audio_channels: Option<f64>,
    /// The audio codec name.
    pub audio_codec: Option<String>,
    /// The file's audio languages.
    pub audio_languages: Option<String>,
    /// The number of audio streams in the file.
    pub audio_stream_count: Option<i32>,
    /// The video's bit depth.
    pub video_bit_depth: Option<i32>,
    /// The video stream's bitrate.
    pub video_bitrate: Option<i64>,
    /// The video codec name.
    pub video_codec: Option<String>,
    /// The video's frame rate, in frames per second.
    #[serde(serialize_with = "models::serialize_decimal")]
    pub video_fps: Option<f64>,
    /// The video's dynamic range.
    pub video_dynamic_range: Option<String>,
    /// The video's dynamic range type.
    pub video_dynamic_range_type: Option<String>,
    /// The video's resolution.
    pub resolution: Option<String>,
    /// The media's run time.
    pub run_time: Option<String>,
    /// The video's scan type.
    pub scan_type: Option<String>,
    /// Subtitle information embedded in the file.
    pub subtitles: Option<String>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}

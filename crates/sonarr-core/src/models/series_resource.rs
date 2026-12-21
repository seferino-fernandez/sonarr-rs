//! The series resource served by the `/series` endpoints.

use crate::models;
use serde::{Deserialize, Serialize};

/// A TV series in the Sonarr library.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesResource {
    /// Sonarr's database id for the series.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub id: Option<models::SeriesId>,
    /// The series' title.
    pub title: Option<String>,
    /// Alternate titles known for the series.
    pub alternate_titles: Option<Vec<models::AlternateTitleResource>>,
    /// The title used for alphabetical sorting.
    pub sort_title: Option<String>,
    /// Whether the series is continuing, ended, or upcoming.
    pub status: Option<models::SeriesStatusType>,
    /// Whether the series has ended.
    pub ended: Option<bool>,
    /// The series' profile name, as displayed in the Sonarr UI.
    pub profile_name: Option<String>,
    /// The series' synopsis.
    pub overview: Option<String>,
    /// When the series' next episode is due to air.
    pub next_airing: Option<jiff::Timestamp>,
    /// When the series' most recent episode aired.
    pub previous_airing: Option<jiff::Timestamp>,
    /// The network the series airs on.
    pub network: Option<String>,
    /// The time of day the series airs, as a display string.
    pub air_time: Option<String>,
    /// Cover images for the series.
    pub images: Option<Vec<models::MediaCover>>,
    /// The series' original language.
    pub original_language: Option<models::Language>,
    /// A URL to a remotely hosted poster image for the series.
    pub remote_poster: Option<String>,
    /// The series' seasons.
    pub seasons: Option<Vec<models::SeasonResource>>,
    /// The year the series first aired.
    pub year: Option<i32>,
    /// The series' filesystem path.
    pub path: Option<String>,
    /// Id of the quality profile applied to the series.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// Whether each season is stored in its own subfolder.
    pub season_folder: Option<bool>,
    /// Whether the series is monitored for downloading.
    pub monitored: Option<bool>,
    /// Whether newly discovered episodes of the series are monitored.
    pub monitor_new_items: Option<models::NewItemMonitorTypes>,
    /// Whether Sonarr matches episodes using scene numbering instead of
    /// TVDB numbering.
    pub use_scene_numbering: Option<bool>,
    /// The series' typical episode runtime, in minutes.
    pub runtime: Option<i32>,
    /// The series' TVDB id.
    pub tvdb_id: Option<i32>,
    /// The series' `TVRage` id.
    pub tv_rage_id: Option<i32>,
    /// The series' `TVMaze` id.
    pub tv_maze_id: Option<i32>,
    /// The series' TMDB id.
    pub tmdb_id: Option<i32>,
    /// When the series first aired.
    pub first_aired: Option<jiff::Timestamp>,
    /// When the series' last known episode aired.
    pub last_aired: Option<jiff::Timestamp>,
    /// The series' type (standard, daily, or anime), which affects episode
    /// numbering and matching.
    pub series_type: Option<models::SeriesTypes>,
    /// A normalized version of the title used for matching.
    pub clean_title: Option<String>,
    /// The series' `IMDb` id.
    pub imdb_id: Option<String>,
    /// A URL-safe slug derived from the title.
    pub title_slug: Option<String>,
    /// The root folder the series is stored under.
    pub root_folder_path: Option<String>,
    /// The series' folder name on disk.
    pub folder: Option<String>,
    /// The series' content certification/rating.
    pub certification: Option<String>,
    /// The series' genres.
    pub genres: Option<Vec<String>>,
    /// Tag ids applied to the series.
    pub tags: Option<Vec<models::TagId>>,
    /// When the series was added to Sonarr.
    pub added: Option<jiff::Timestamp>,
    /// The options that were applied when the series was added.
    pub add_options: Option<models::AddSeriesOptions>,
    /// The series' external ratings.
    pub ratings: Option<models::Ratings>,
    /// File and episode statistics for the series.
    pub statistics: Option<models::SeriesStatisticsResource>,
    /// Whether the series' episode list has changed since it was last
    /// refreshed.
    pub episodes_changed: Option<bool>,
    /// Id of the language profile applied to the series.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub language_profile_id: Option<models::LanguageProfileId>,
    /// The series' language.
    pub language: Option<models::Language>,
    /// The series' title in its original language.
    pub original_title: Option<String>,
    /// The original title normalized for matching.
    pub clean_original_title: Option<String>,
    /// The series' pending folder path.
    pub pending_path: Option<String>,
    /// The season type the series uses.
    pub season_type: Option<String>,
    /// The series' folders, one per language.
    pub folders: Option<Vec<models::SeriesFolderResource>>,
    /// The season types available for the series.
    pub season_types: Option<Vec<models::SeasonTypeResource>>,
    /// The series' title and overview translated into other languages.
    pub translations: Option<Vec<models::SeriesTranslationResource>>,
    /// Server fields this model doesn't type, kept so a GET then PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}

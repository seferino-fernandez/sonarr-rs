//! One file to import with Sonarr's `ManualImport` command.

use crate::models;
use serde::Serialize;

/// One file in a `ManualImport` command body: where it is, which series and
/// episodes it belongs to, and the quality, languages and release details to
/// record.
///
/// This is Sonarr's `ManualImportFile`, a request-only shape: it is
/// serialized into the command body but never read back from a response.
/// Build one from a manual-import candidate or a reprocessed item with
/// [`ManualImportFile::from_item`]. Unset fields are omitted from the body.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualImportFile {
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The name of the folder the file was found in, which Sonarr parses for
    /// release details the file name lacks.
    pub folder_name: Option<String>,
    /// The id of the series to import the file to.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub series_id: Option<models::SeriesId>,
    /// The ids of the episodes the file contains.
    pub episode_ids: Option<Vec<models::EpisodeId>>,
    /// The id of the existing episode file this import replaces, if any.
    #[serde(default, deserialize_with = "models::deserialize_optional_id")]
    pub episode_file_id: Option<models::EpisodeFileId>,
    /// The quality to record for the file.
    pub quality: Option<models::QualityModel>,
    /// The languages to record for the file.
    pub languages: Option<Vec<models::Language>>,
    /// The release group to record for the file.
    pub release_group: Option<String>,
    /// Bitfield of indexer flags of the release the file came from.
    pub indexer_flags: Option<i32>,
    /// The type of release the file came from.
    pub release_type: Option<models::ReleaseType>,
    /// The download client's id for the download the file came from, so
    /// Sonarr can finish tracking that download.
    pub download_id: Option<String>,
    /// Fields this model doesn't type, such as ones a newer Sonarr accepts.
    /// Serialized as top-level keys of this object.
    #[serde(flatten, default)]
    pub extra: models::UnknownFields,
}

impl ManualImportFile {
    /// Maps a manual-import item, as `GET /manualimport` (a candidate) or
    /// `POST /manualimport` (a reprocessed item) returns it, to the file to
    /// import.
    ///
    /// - `seriesId` is the item's positive `seriesId`, or else `series.id`
    ///   (candidates carry only the `series` object).
    /// - `episodeIds` is the item's non-empty `episodeIds`, or else the ids of
    ///   its `episodes` (Sonarr returns a reprocessed item's `episodeIds` as
    ///   `null` in favour of the full episodes).
    /// - `path`, `folderName`, `episodeFileId`, `quality`, `languages`,
    ///   `releaseGroup`, `indexerFlags`, `releaseType` and `downloadId` are
    ///   copied when present.
    ///
    /// Other keys, such as `rejections` or `customFormats`, are dropped. The
    /// result is not validated here; [`ManualImport::run`]
    /// rejects a file with no path, series id or episode ids before sending.
    ///
    /// [`ManualImport::run`]: crate::client::ManualImport::run
    ///
    /// # Errors
    ///
    /// Returns a [`serde_json::Error`] when `item` is not a JSON object, or a
    /// field it shares with the manual-import models has the wrong type.
    pub fn from_item(item: serde_json::Value) -> serde_json::Result<ManualImportFile> {
        let mut item: models::ManualImportResource = serde_json::from_value(item)?;
        // `seriesId` and `episodeIds` belong to the reprocess shape, which the
        // candidate model does not type, so they land in its `extra` map.
        let series_id: Option<i32> = take_extra(&mut item.extra, "seriesId")?;
        let episode_ids: Option<Vec<models::EpisodeId>> =
            take_extra(&mut item.extra, "episodeIds")?;
        let series_id = series_id
            .and_then(|id| models::SeriesId::try_from(id).ok())
            .or_else(|| item.series.as_ref().and_then(|series| series.id));
        let episode_ids = episode_ids
            .filter(|ids| !ids.is_empty())
            .or_else(|| {
                item.episodes
                    .map(|episodes| episodes.iter().filter_map(|episode| episode.id).collect())
            })
            .filter(|ids: &Vec<models::EpisodeId>| !ids.is_empty());
        Ok(ManualImportFile {
            path: item.path,
            folder_name: item.folder_name,
            series_id,
            episode_ids,
            episode_file_id: item.episode_file_id.and_then(models::LinkedId::id),
            quality: item.quality,
            languages: item.languages,
            release_group: item.release_group,
            indexer_flags: item.indexer_flags,
            release_type: item.release_type,
            download_id: item.download_id,
            extra: models::UnknownFields::default(),
        })
    }
}

/// Removes `key` from `extra` and decodes it, treating an absent key and an
/// explicit `null` alike as `None`.
fn take_extra<T: serde::de::DeserializeOwned>(
    extra: &mut models::UnknownFields,
    key: &str,
) -> serde_json::Result<Option<T>> {
    extra
        .remove(key)
        .map(serde_json::from_value::<Option<T>>)
        .transpose()
        .map(Option::flatten)
}

#[cfg(test)]
mod tests {
    use super::ManualImportFile;
    use serde_json::json;

    fn id<T: TryFrom<i32, Error = crate::Error>>(value: i32) -> T {
        T::try_from(value).unwrap()
    }

    fn ids<T: TryFrom<i32, Error = crate::Error>, const N: usize>(values: [i32; N]) -> Vec<T> {
        values.into_iter().map(id).collect()
    }

    fn map(item: serde_json::Value) -> ManualImportFile {
        ManualImportFile::from_item(item).unwrap()
    }

    #[test]
    fn candidate_takes_series_id_from_series_and_episode_ids_from_episodes() {
        let file = map(json!({
            "id": 1,
            "path": "/downloads/Show.S01E01E02.1080p/Show.S01E01E02.1080p.mkv",
            "relativePath": "Show.S01E01E02.1080p.mkv",
            "folderName": "Show.S01E01E02.1080p",
            "name": "Show.S01E01E02.1080p",
            "size": 1024,
            "series": { "id": 12, "title": "Show", "tvdbId": 349_232 },
            "seasonNumber": 1,
            "episodes": [
                { "id": 101, "seasonNumber": 1, "episodeNumber": 1 },
                { "id": 102, "seasonNumber": 1, "episodeNumber": 2 }
            ],
            "releaseGroup": "GRP",
            "quality": { "quality": { "id": 3, "name": "WEBDL-1080p" }, "revision": { "version": 1 } },
            "languages": [{ "id": 1, "name": "English" }],
            "indexerFlags": 0,
            "releaseType": "multiEpisode",
            "downloadId": "ABC123",
            "customFormats": [],
            "rejections": [{ "reason": "Not an upgrade", "type": "permanent" }]
        }));
        assert_eq!(
            serde_json::to_value(&file).unwrap(),
            json!({
                "path": "/downloads/Show.S01E01E02.1080p/Show.S01E01E02.1080p.mkv",
                "folderName": "Show.S01E01E02.1080p",
                "seriesId": 12,
                "episodeIds": [101, 102],
                "quality": { "quality": { "id": 3, "name": "WEBDL-1080p" }, "revision": { "version": 1 } },
                "languages": [{ "id": 1, "name": "English" }],
                "releaseGroup": "GRP",
                "indexerFlags": 0,
                "releaseType": "multiEpisode",
                "downloadId": "ABC123"
            })
        );
    }

    #[test]
    fn reprocessed_item_with_null_episode_ids_takes_them_from_episodes() {
        let file = map(json!({
            "id": 1,
            "path": "/downloads/Show.S01E03.mkv",
            "seriesId": 12,
            "seasonNumber": 1,
            "episodes": [{ "id": 103, "seasonNumber": 1, "episodeNumber": 3 }],
            "episodeIds": null,
            "rejections": []
        }));
        assert_eq!(file.series_id, Some(id(12)));
        assert_eq!(file.episode_ids, Some(ids([103])));
        assert_eq!(file.path.as_deref(), Some("/downloads/Show.S01E03.mkv"));
    }

    #[test]
    fn explicit_episode_ids_win_over_episodes() {
        let file = map(json!({
            "path": "/downloads/Show.S01E03.mkv",
            "seriesId": 12,
            "episodes": [{ "id": 103 }],
            "episodeIds": [104, 105]
        }));
        assert_eq!(file.episode_ids, Some(ids([104, 105])));
    }

    #[test]
    fn explicit_series_id_wins_and_an_unset_zero_falls_back_to_series() {
        let explicit = map(json!({ "path": "/a.mkv", "seriesId": 7, "series": { "id": 12 } }));
        assert_eq!(explicit.series_id, Some(id(7)));
        let unset = map(json!({ "path": "/a.mkv", "seriesId": 0, "series": { "id": 12 } }));
        assert_eq!(unset.series_id, Some(id(12)));
    }

    #[test]
    fn an_empty_episode_ids_list_falls_back_and_nothing_found_stays_unset() {
        let fallback = map(json!({ "episodeIds": [], "episodes": [{ "id": 103 }] }));
        assert_eq!(fallback.episode_ids, Some(ids([103])));
        let missing = map(json!({ "path": "/a.mkv", "episodes": [] }));
        assert_eq!(missing.series_id, None);
        assert_eq!(missing.episode_ids, None);
    }

    #[test]
    fn a_mistyped_field_is_an_error() {
        ManualImportFile::from_item(json!({ "seriesId": "twelve" })).unwrap_err();
        ManualImportFile::from_item(json!(["not", "an", "object"])).unwrap_err();
    }
}

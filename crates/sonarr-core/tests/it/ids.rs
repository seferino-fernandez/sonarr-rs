//! Contracts for the validated id newtypes, paging and flag enums.

use serde_json::json;
use sonarr_core::models::{
    AddImportListExclusion, Blocklist, DeleteFiles, ForceSave, QualityProfileId, RemoveFromClient,
    SeriesId, SkipRedownload, TagId,
};
use sonarr_core::{Error, models};

/// The field an `InvalidInput` refusal names, or `None` for any other result.
fn refused_field<T>(result: Result<T, Error>) -> Option<String> {
    if let Err(Error::InvalidInput { field, .. }) = result {
        Some(field.into_owned())
    } else {
        None
    }
}

#[test]
fn ids_accept_positive_values_only() {
    assert_eq!(SeriesId::try_from(1).unwrap().get(), 1);
    assert_eq!(SeriesId::try_from(i32::MAX).unwrap().get(), i32::MAX);
    assert_eq!(
        refused_field(SeriesId::try_from(0)),
        Some("series_id".to_owned())
    );
    assert_eq!(
        refused_field(SeriesId::try_from(-1)),
        Some("series_id".to_owned())
    );
    assert_eq!(refused_field(TagId::try_from(0)), Some("tag_id".to_owned()));
}

#[test]
fn ids_parse_from_text() {
    assert_eq!("42".parse::<SeriesId>().unwrap().get(), 42);
    assert_eq!(
        refused_field("-3".parse::<SeriesId>()),
        Some("series_id".to_owned())
    );
    assert_eq!(
        refused_field("0".parse::<SeriesId>()),
        Some("series_id".to_owned())
    );
    assert_eq!(
        refused_field("abc".parse::<SeriesId>()),
        Some("series_id".to_owned())
    );
    assert_eq!(SeriesId::try_from(7).unwrap().to_string(), "7");
}

#[test]
fn ids_are_transparent_on_the_wire() {
    let id = SeriesId::try_from(9).unwrap();
    assert_eq!(serde_json::to_value(id).unwrap(), json!(9));
    assert_eq!(serde_json::from_value::<SeriesId>(json!(9)).unwrap(), id);
    serde_json::from_value::<SeriesId>(json!(0)).unwrap_err();
    serde_json::from_value::<Vec<TagId>>(json!([1, -2])).unwrap_err();
}

#[test]
fn unsaved_zero_ids_in_models_read_as_absent() {
    let series: models::SeriesResource =
        serde_json::from_value(json!({"id": 3, "qualityProfileId": 0, "tags": [1, 2]})).unwrap();
    assert_eq!(series.id, Some(SeriesId::try_from(3).unwrap()));
    assert_eq!(series.quality_profile_id, None::<QualityProfileId>);
    assert_eq!(
        series.tags,
        Some(vec![
            TagId::try_from(1).unwrap(),
            TagId::try_from(2).unwrap()
        ])
    );
    let unsaved: models::SeriesResource =
        serde_json::from_value(json!({"id": 0, "qualityProfileId": null})).unwrap();
    assert_eq!(unsaved.id, None);
    assert_eq!(unsaved.quality_profile_id, None);
}

#[test]
fn flags_default_to_the_upstream_default_and_convert_from_bool() {
    assert_eq!(ForceSave::default(), ForceSave::No);
    assert_eq!(DeleteFiles::default(), DeleteFiles::No);
    assert_eq!(
        AddImportListExclusion::default(),
        AddImportListExclusion::No
    );
    assert_eq!(RemoveFromClient::default(), RemoveFromClient::Yes);
    assert_eq!(Blocklist::default(), Blocklist::No);
    assert_eq!(SkipRedownload::default(), SkipRedownload::No);
    assert_eq!(ForceSave::from(true), ForceSave::Yes);
    assert_eq!(DeleteFiles::from(false), DeleteFiles::No);
    assert!(bool::from(Blocklist::Yes));
    assert!(!bool::from(SkipRedownload::No));
}

//! Which calls an adapter must confirm before running them.

use sonarr_catalog::Operation;
use sonarr_catalog::ops::series::{Update, UpdateParams};
use sonarr_catalog::ops::tags;
use sonarr_core::models::{SeriesId, SeriesResource, TagId};

#[test]
fn a_call_is_confirmed_when_its_operation_is_destructive() {
    let id = TagId::try_from(1).unwrap();
    assert!(tags::Delete::needs_confirmation(&id));
    assert!(!tags::Get::needs_confirmation(&id));
}

#[test]
fn a_series_update_is_confirmed_only_when_it_may_move_files() {
    for move_files in [true, false] {
        let params = UpdateParams {
            id: SeriesId::try_from(1).unwrap(),
            series: SeriesResource::default(),
            move_files,
        };
        assert_eq!(Update::needs_confirmation(&params), move_files);
    }
}

use serde_json::json;
use sonarr_catalog::view::value_cell;
use sonarr_catalog::{Column, View};

const COLUMNS: &[Column] = &[Column::new("id", "ID"), Column::list("tags", "Tags", ", ")];

#[test]
fn columns_show_one_row_per_array_item() {
    let view = View::Columns { columns: COLUMNS };
    let rows = view.rows(&json!([{"id": 1, "tags": [2, 3]}, {"id": 4}]));
    assert_eq!(rows, [["1", "2, 3"], ["4", ""]]);
}

#[test]
fn columns_show_one_row_for_a_single_object() {
    let view = View::Columns { columns: COLUMNS };
    assert_eq!(view.rows(&json!({"id": 7, "tags": []})), [["7", ""]]);
}

#[test]
fn nested_views_show_the_wrapped_records() {
    let view = View::Nested {
        key: "records",
        columns: COLUMNS,
    };
    let page = json!({"page": 1, "records": [{"id": 1}, {"id": 2}]});
    assert_eq!(view.rows(&page), [["1", ""], ["2", ""]]);
    assert_eq!(view.rows(&json!({"page": 1})), Vec::<Vec<String>>::new());
}

#[test]
fn a_receipt_has_no_columns_or_rows() {
    assert!(View::Receipt.columns().is_empty());
    assert_eq!(
        View::Receipt.rows(&json!({"id": 1})),
        Vec::<Vec<String>>::new()
    );
}

#[test]
fn fields_show_their_columns_for_one_object() {
    let view = View::Fields { fields: COLUMNS };
    assert_eq!(view.columns().len(), 2);
    assert_eq!(view.rows(&json!({"id": 3})), [["3", ""]]);
}

#[test]
fn a_column_names_its_key_and_label() {
    let column = Column::new("seriesId", "Series ID");
    assert_eq!((column.key(), column.label()), ("seriesId", "Series ID"));
}

#[test]
fn a_list_column_shows_a_non_array_as_a_plain_cell() {
    assert_eq!(COLUMNS[1].cell(&json!({"tags": "none"})), "none");
}

#[test]
fn cells_render_scalars_as_text_and_structures_as_compact_json() {
    assert_eq!(value_cell(None), "");
    assert_eq!(value_cell(Some(&json!(null))), "");
    assert_eq!(value_cell(Some(&json!("a"))), "a");
    assert_eq!(value_cell(Some(&json!(true))), "true");
    assert_eq!(value_cell(Some(&json!(2.5))), "2.5");
    assert_eq!(value_cell(Some(&json!({"a": [1]}))), r#"{"a":[1]}"#);
}

#[test]
fn provider_operations_override_the_list_view_where_their_output_differs() {
    use sonarr_catalog::Operation;
    use sonarr_catalog::ops::providers::{BulkDelete, Delete, Schema, Test, TestAll};
    use sonarr_catalog::views::{
        PROVIDER_SCHEMA, PROVIDER_TEST, PROVIDER_TEST_ALL, PROVIDERS, RECEIPT,
    };
    use sonarr_core::client::providers::Indexer;

    let shown = |view: View| format!("{view:?}");
    let cases = [
        (Schema::<Indexer>::SPEC.view, PROVIDER_SCHEMA),
        (Test::<Indexer>::SPEC.view, PROVIDER_TEST),
        (TestAll::<Indexer>::SPEC.view, PROVIDER_TEST_ALL),
        (Delete::<Indexer>::SPEC.view, RECEIPT),
        (BulkDelete::<Indexer>::SPEC.view, RECEIPT),
    ];
    for (actual, expected) in cases {
        assert_ne!(shown(expected), shown(PROVIDERS));
        assert_eq!(shown(actual), shown(expected));
    }
}

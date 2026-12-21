use std::any::type_name;
use std::collections::BTreeSet;

use sonarr_catalog::{Operation, Visitor, visit};

use super::harness::{Row, mismatch};
use super::{activity, library, profiles, providers, settings, system};

pub(super) fn rows() -> Vec<Row> {
    let groups = [
        library::rows(),
        system::rows(),
        profiles::rows(),
        activity::rows(),
        providers::rows(),
        settings::rows(),
        #[cfg(feature = "v5")]
        library::v5_rows(),
        #[cfg(feature = "v5")]
        activity::v5_rows(),
    ];
    groups.into_iter().flatten().collect()
}

struct Names(Vec<&'static str>);

impl Visitor for Names {
    fn operation<O: Operation>(&mut self) {
        self.0.push(type_name::<O>());
    }
}

fn visited() -> Vec<&'static str> {
    let mut names = Names(Vec::new());
    visit(&mut names);
    names.0
}

#[test]
fn every_operation_has_exactly_one_row() {
    let operations = visited();
    let rows: Vec<&str> = rows().iter().map(|row| row.operation).collect();
    let operation_set: BTreeSet<&str> = operations.iter().copied().collect();
    let row_set: BTreeSet<&str> = rows.iter().copied().collect();
    let missing: Vec<_> = operation_set.difference(&row_set).collect();
    let unknown: Vec<_> = row_set.difference(&operation_set).collect();
    assert!(missing.is_empty(), "operations without a row: {missing:#?}");
    assert!(unknown.is_empty(), "rows naming no operation: {unknown:#?}");
    assert_eq!(rows.len(), row_set.len(), "an operation has two rows");
    assert_eq!(rows.len(), operations.len());
}

#[tokio::test]
async fn every_operation_sends_exactly_its_rows_requests() {
    let mut failures = Vec::new();
    for row in rows() {
        failures.extend(mismatch(row).await);
    }
    assert!(
        failures.is_empty(),
        "{} rows differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

//! Checks on the expanded routes the request table exercises.

use std::collections::BTreeSet;

use super::harness::Row;
use super::table::rows;

/// A method and a path template, such as `("GET", "/api/v3/series/{id}")`.
type Route = (String, String);

/// Every route a request-table row sends a request to.
fn implemented() -> BTreeSet<Route> {
    rows().iter().flat_map(Row::routes).collect()
}

fn route(method: &str, path: &str) -> Route {
    (method.to_owned(), path.to_owned())
}

#[test]
fn a_provider_kind_route_is_documented_per_kind() {
    let implemented = implemented();
    for kind in [
        "downloadclient",
        "importlist",
        "indexer",
        "metadata",
        "notification",
    ] {
        assert!(
            implemented.contains(&route("GET", &format!("/api/v3/{kind}/{{id}}"))),
            "{kind}"
        );
    }
    assert!(implemented.iter().all(|(_, path)| !path.contains("{kind}")));
}

//! Result envelopes: a collection with its paging, a record shown whole or
//! as its summary, and the receipt of a write without a body.

use std::borrow::Cow;
use std::marker::PhantomData;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, Serializer};

use crate::items::Items;

impl<S, F: Into<S>> Items<Projection<S, F>> {
    /// Each record as its summary, or whole when `verbose`.
    #[must_use]
    pub fn project(records: Vec<F>, verbose: bool) -> Self {
        records
            .into_iter()
            .map(|record| Projection::new(record, verbose))
            .collect::<Vec<_>>()
            .into()
    }
}

/// A record as its compact summary, or whole.
///
/// Its schema is the summary's: a summary keeps a subset of the record's
/// fields under the same keys and leaves its objects open, so a whole record
/// matches it too.
#[derive(Debug)]
pub enum Projection<S, F> {
    /// The compact view.
    Summary(S),
    /// The whole record.
    Full(F),
}

impl<S, F: Into<S>> Projection<S, F> {
    /// `record` whole when `verbose`, else as its summary.
    #[must_use]
    pub fn new(record: F, verbose: bool) -> Self {
        if verbose {
            Self::Full(record)
        } else {
            Self::Summary(record.into())
        }
    }
}

impl<S: Serialize, F: Serialize> Serialize for Projection<S, F> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        match self {
            Self::Summary(summary) => summary.serialize(serializer),
            Self::Full(record) => record.serialize(serializer),
        }
    }
}

impl<S: JsonSchema, F> JsonSchema for Projection<S, F> {
    fn schema_name() -> Cow<'static, str> {
        S::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        S::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        S::json_schema(generator)
    }
}

/// A whole record, advertised by the schema of its summary `S`.
pub struct Record<F, S>(pub F, PhantomData<fn() -> S>);

impl<F, S> Record<F, S> {
    /// Wraps `record`.
    #[must_use]
    pub const fn new(record: F) -> Self {
        Self(record, PhantomData)
    }
}

impl<F: std::fmt::Debug, S> std::fmt::Debug for Record<F, S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Record").field(&self.0).finish()
    }
}

impl<F: Serialize, S> Serialize for Record<F, S> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        self.0.serialize(serializer)
    }
}

impl<F, S: JsonSchema> JsonSchema for Record<F, S> {
    fn schema_name() -> Cow<'static, str> {
        S::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        S::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        S::json_schema(generator)
    }
}

/// The receipt of a write that returns no body: the ids it affected and
/// their count.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Receipt {
    /// Ids of the affected resources, when the write names them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<i32>,
    /// How many resources the write affected.
    pub count: usize,
}

impl Receipt {
    /// The receipt of a write to `ids`.
    #[must_use]
    pub fn ids<I: Into<i32>>(ids: impl IntoIterator<Item = I>) -> Self {
        let ids: Vec<i32> = ids.into_iter().map(Into::into).collect();
        Self {
            count: ids.len(),
            ids,
        }
    }

    /// The receipt of a write that affected `count` unnamed resources.
    #[must_use]
    pub const fn count(count: usize) -> Self {
        Self {
            ids: Vec::new(),
            count,
        }
    }
}

#[cfg(test)]
mod tests {
    use schemars::JsonSchema;
    use serde::Serialize;
    use serde_json::json;

    use super::{Items, Projection, Receipt, Record};

    #[derive(Debug, Serialize, JsonSchema)]
    struct Summary {
        id: i32,
    }

    #[derive(Debug, Serialize)]
    struct Whole {
        id: i32,
        extra: bool,
    }

    impl From<Whole> for Summary {
        fn from(whole: Whole) -> Self {
            Self { id: whole.id }
        }
    }

    fn records() -> Vec<Whole> {
        vec![Whole { id: 1, extra: true }]
    }

    #[test]
    fn items_project_records_and_report_paging() {
        let compact = Items::<Projection<Summary, Whole>>::project(records(), false);
        let compact = serde_json::to_value(compact).unwrap();
        assert_eq!(compact, json!({"items": [{"id": 1}], "count": 1}));
        let whole = Items::<Projection<Summary, Whole>>::project(records(), true);
        let whole = serde_json::to_value(whole.paged(Some(2), Some(10), Some(11))).unwrap();
        assert_eq!(
            whole,
            json!({"items": [{"id": 1, "extra": true}], "count": 1, "page": 2, "page_size": 10, "total_records": 11})
        );
        let negative = Items::<i32>::from(Vec::new()).paged(Some(-1), Some(-1), Some(-1));
        assert_eq!(
            serde_json::to_value(negative).unwrap(),
            json!({"items": [], "count": 0})
        );
    }

    #[test]
    fn a_projection_and_a_record_are_advertised_by_the_summary() {
        let summary = schemars::schema_for!(Summary);
        assert_eq!(schemars::schema_for!(Projection<Summary, Whole>), summary);
        assert_eq!(schemars::schema_for!(Record<Whole, Summary>), summary);
        assert_eq!(
            Projection::<Summary, Whole>::schema_id(),
            Summary::schema_id()
        );
        assert_eq!(Record::<Whole, Summary>::schema_id(), Summary::schema_id());
        assert_eq!(Projection::<Summary, Whole>::schema_name(), "Summary");
        assert_eq!(Record::<Whole, Summary>::schema_name(), "Summary");
        let record = Record::<Whole, Summary>::new(Whole {
            id: 2,
            extra: false,
        });
        assert_eq!(
            serde_json::to_value(&record).unwrap(),
            json!({"id": 2, "extra": false})
        );
        assert_eq!(
            format!("{record:?}"),
            "Record(Whole { id: 2, extra: false })"
        );
    }

    #[test]
    fn a_receipt_names_its_ids_or_only_counts() {
        let named = serde_json::to_value(Receipt::ids([4_i32, 5])).unwrap();
        assert_eq!(named, json!({"ids": [4, 5], "count": 2}));
        assert_eq!(
            serde_json::to_value(Receipt::count(3)).unwrap(),
            json!({"count": 3})
        );
    }
}

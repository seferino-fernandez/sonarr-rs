//! Validated page numbers and page sizes for paged tools.
//!
//! Both are checked as they decode, so an out-of-range value is refused with
//! the other argument errors, before any request.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer};
use sonarr_core::models::SortDirection;
use sonarr_core::requests::Paging;

/// A one-based page number; 1 when omitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page(u32);

impl Page {
    /// The page number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for Page {
    fn default() -> Self {
        Self(1)
    }
}

impl<'de> Deserialize<'de> for Page {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let page = u32::deserialize(deserializer)?;
        if page == 0 {
            return Err(serde::de::Error::custom("must be at least 1"));
        }
        Ok(Self(page))
    }
}

impl JsonSchema for Page {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Page".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "minimum": 1,
            "default": 1,
            "description": "One-based page number."
        })
    }
}

/// Records per page: 1 to 100, 25 when omitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageSize(u32);

impl PageSize {
    /// The largest page size a tool accepts.
    pub const MAX: u32 = 100;
    /// The page size when the caller gives none.
    pub const DEFAULT: u32 = 25;

    /// The page size.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Default for PageSize {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

impl<'de> Deserialize<'de> for PageSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let size = u32::deserialize(deserializer)?;
        if size == 0 || size > Self::MAX {
            return Err(serde::de::Error::custom("must be between 1 and 100"));
        }
        Ok(Self(size))
    }
}

impl JsonSchema for PageSize {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "PageSize".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "minimum": 1,
            "maximum": Self::MAX,
            "default": Self::DEFAULT,
            "description": "Records per page."
        })
    }
}

/// The core paging of a paged tool's arguments.
pub(super) fn paging(
    page: Page,
    page_size: PageSize,
    sort_key: Option<String>,
    sort_direction: Option<SortDirection>,
) -> Paging {
    Paging {
        page: Some(page.get()),
        page_size: Some(page_size.get()),
        sort_key,
        sort_direction,
    }
}

/// One page of `items` and the paging it was cut with, for a list Sonarr
/// does not page itself.
pub(super) fn page_of<T>(items: Vec<T>, page: Page, page_size: PageSize) -> (Vec<T>, usize) {
    let total = items.len();
    let size = usize::try_from(page_size.get()).unwrap_or(usize::MAX);
    let skip = usize::try_from(page.get().saturating_sub(1))
        .unwrap_or(usize::MAX)
        .saturating_mul(size);
    (items.into_iter().skip(skip).take(size).collect(), total)
}

#[cfg(test)]
mod tests {
    use schemars::JsonSchema;
    use serde_json::json;

    use super::{Page, PageSize, page_of};

    #[test]
    fn paging_schemas_are_inlined_bounded_integers() {
        let mut generator = schemars::SchemaGenerator::default();
        let page = serde_json::to_value(generator.subschema_for::<Page>()).unwrap();
        let page_size = serde_json::to_value(generator.subschema_for::<PageSize>()).unwrap();
        assert!(generator.definitions().is_empty());
        assert_eq!(
            page,
            json!({"type": "integer", "minimum": 1, "default": 1, "description": "One-based page number."})
        );
        assert_eq!(
            page_size,
            json!({"type": "integer", "minimum": 1, "maximum": 100, "default": 25, "description": "Records per page."})
        );
        assert_eq!(Page::schema_name(), "Page");
        assert_eq!(PageSize::schema_name(), "PageSize");
    }

    #[test]
    fn a_page_is_at_least_one_and_defaults_to_one() {
        assert_eq!(Page::default().get(), 1);
        assert_eq!(serde_json::from_value::<Page>(json!(3)).unwrap().get(), 3);
        let error = serde_json::from_value::<Page>(json!(0)).unwrap_err();
        assert_eq!(error.to_string(), "must be at least 1");
    }

    #[test]
    fn a_page_size_is_one_to_a_hundred_and_defaults_to_25() {
        assert_eq!(PageSize::default().get(), 25);
        for size in [1, 100] {
            let decoded = serde_json::from_value::<PageSize>(json!(size)).unwrap();
            assert_eq!(decoded.get(), size);
        }
        for size in [0, 101] {
            let error = serde_json::from_value::<PageSize>(json!(size)).unwrap_err();
            assert_eq!(error.to_string(), "must be between 1 and 100");
        }
    }

    #[test]
    fn a_local_page_cuts_the_requested_slice() {
        let size = |n| serde_json::from_value::<PageSize>(json!(n)).unwrap();
        let page = |n| serde_json::from_value::<Page>(json!(n)).unwrap();
        assert_eq!(
            page_of(vec![1, 2, 3, 4, 5], page(2), size(2)),
            (vec![3, 4], 5)
        );
        assert_eq!(page_of(vec![1, 2, 3], page(1), size(2)), (vec![1, 2], 3));
        assert_eq!(page_of(vec![1, 2, 3], page(3), size(2)), (Vec::new(), 3));
    }
}

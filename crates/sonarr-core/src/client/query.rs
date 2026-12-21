//! Query pairs built from a query struct's fields.

use std::fmt::Display;

/// Query pairs for one request, built from a query struct's fields.
///
/// Each method adds its pairs only when there is something to send, so an
/// unset field never reaches the wire and Sonarr's own default applies.
#[derive(Debug, Default)]
pub(crate) struct Query {
    pairs: Vec<(&'static str, String)>,
}

impl Query {
    /// Adds `name=value` when `value` is `Some`.
    pub(crate) fn opt(mut self, name: &'static str, value: Option<impl Display>) -> Self {
        if let Some(value) = value {
            self.pairs.push((name, value.to_string()));
        }
        self
    }

    /// Adds one `name=value` pair per item, so `name` repeats. Adds nothing
    /// for no items.
    pub(crate) fn many(
        mut self,
        name: &'static str,
        values: impl IntoIterator<Item = impl Display>,
    ) -> Self {
        self.pairs
            .extend(values.into_iter().map(|value| (name, value.to_string())));
        self
    }

    /// Borrows the pairs in the shape the transport takes.
    pub(crate) fn pairs(&self) -> Vec<(&str, &str)> {
        self.pairs
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Query;

    #[test]
    fn query_opt_adds_only_set_values() {
        let query = Query::default()
            .opt("a", Some(1))
            .opt("b", None::<i32>)
            .opt("c", Some("x y"));
        assert_eq!(query.pairs(), vec![("a", "1"), ("c", "x y")]);
    }

    #[test]
    fn query_many_repeats_the_key_and_adds_nothing_for_no_items() {
        let query = Query::default()
            .many("ids", [1, 2])
            .many("none", Vec::<i32>::new());
        assert_eq!(query.pairs(), vec![("ids", "1"), ("ids", "2")]);
    }
}

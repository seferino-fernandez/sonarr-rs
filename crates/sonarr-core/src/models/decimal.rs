//! Writes decimal fields the way Sonarr does: a whole number without `.0`.

use serde::Serialize;
use serde::ser::{SerializeSeq, Serializer};

/// The first whole number `f64` cannot tell from its neighbour, 2^53.
const EXACT_LIMIT: f64 = 9_007_199_254_740_992.0;

/// `value` as an integer, when it is a whole number `f64` holds exactly.
fn whole(value: f64) -> Option<i64> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number below 2^53 converts exactly"
    )]
    (value.fract() == 0.0 && value.abs() < EXACT_LIMIT).then_some(value as i64)
}

/// One decimal, serialized without `.0` when it is whole.
struct Decimal(f64);

impl Serialize for Decimal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match whole(self.0) {
            Some(value) => serializer.serialize_i64(value),
            None => serializer.serialize_f64(self.0),
        }
    }
}

/// Serializes an optional decimal field, for `serialize_with`.
#[doc(hidden)]
pub fn serialize_decimal<S: Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serializer.serialize_some(&Decimal(*value)),
        None => serializer.serialize_none(),
    }
}

/// Serializes an optional rating, for `serialize_with`. Sonarr sends an unset
/// rating as `0` and any other with its decimal point, as in `8.0`.
#[expect(clippy::ref_option, reason = "serde passes a reference to the field")]
pub(crate) fn serialize_rating<S: Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) if *value == 0.0 => serializer.serialize_some(&0),
        value => value.serialize(serializer),
    }
}

/// Serializes an optional list of decimals, for `serialize_with`.
#[expect(clippy::ref_option, reason = "serde passes a reference to the field")]
pub(crate) fn serialize_decimals<S: Serializer>(
    values: &Option<Vec<f64>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let Some(values) = values else {
        return serializer.serialize_none();
    };
    let mut list = serializer.serialize_seq(Some(values.len()))?;
    for value in values {
        list.serialize_element(&Decimal(*value))?;
    }
    list.end()
}

#[cfg(test)]
mod tests {
    use super::Decimal;

    #[test]
    fn whole_numbers_lose_their_fraction_and_others_are_unchanged() {
        for (value, json) in [
            (0.0, "0"),
            (75.0, "75"),
            (-3.0, "-3"),
            (7.5, "7.5"),
            (23.976, "23.976"),
            (3_173_745_950.0, "3173745950"),
            (9_007_199_254_740_991.0, "9007199254740991"),
            (9_007_199_254_740_992.0, "9007199254740992.0"),
        ] {
            assert_eq!(serde_json::to_string(&Decimal(value)).unwrap(), json);
        }
    }
}

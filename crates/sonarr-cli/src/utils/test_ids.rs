//! Typed ids for unit tests.

/// A test id of whichever id type the call site expects.
pub(crate) fn id<T: TryFrom<i32, Error = sonarr_core::Error>>(value: i32) -> T {
    T::try_from(value).expect("test ids are positive")
}

/// A test id in a field that points at another record.
pub(crate) fn linked<T: TryFrom<i32, Error = sonarr_core::Error>>(
    value: i32,
) -> sonarr_core::models::LinkedId<T> {
    sonarr_core::models::LinkedId::Id(id(value))
}

/// Test ids of whichever id type the call site expects.
pub(crate) fn ids<T: TryFrom<i32, Error = sonarr_core::Error>, const N: usize>(
    values: [i32; N],
) -> Vec<T> {
    values.into_iter().map(id).collect()
}

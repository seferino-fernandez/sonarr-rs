//! Typed ids for unit tests.

/// A test id of whichever id type the call site expects.
pub(crate) fn id<T: TryFrom<i32, Error = sonarr_core::Error>>(value: i32) -> T {
    T::try_from(value).expect("test ids are positive")
}

/// Test ids of whichever id type the call site expects.
pub(crate) fn ids<T: TryFrom<i32, Error = sonarr_core::Error>, const N: usize>(
    values: [i32; N],
) -> Vec<T> {
    values.into_iter().map(id).collect()
}

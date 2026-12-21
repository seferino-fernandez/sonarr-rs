//! Filter helpers shared by commands with presence-switch filters.

/// `Some(true)` for a set presence switch, `None` (not sent) otherwise.
pub(crate) fn switch(set: bool) -> Option<bool> {
    set.then_some(true)
}

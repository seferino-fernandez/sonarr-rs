//! Filter helpers shared by the activity commands.

/// `Some(true)` for a set presence switch, `None` (not sent) otherwise.
pub(crate) fn switch(set: bool) -> Option<bool> {
    set.then_some(true)
}

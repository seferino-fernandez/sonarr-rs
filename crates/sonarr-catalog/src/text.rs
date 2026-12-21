//! Help and description text.

use std::borrow::Cow;

/// Text that is either written out or built once from shared vocabulary.
#[derive(Clone, Copy, Debug)]
pub enum Text {
    /// Literal text.
    Static(&'static str),
    /// Text built from constants, such as a provider kind's nouns.
    Computed(fn() -> String),
}

impl From<&'static str> for Text {
    fn from(text: &'static str) -> Self {
        Self::Static(text)
    }
}

impl Text {
    /// The text.
    #[must_use]
    pub fn get(&self) -> Cow<'static, str> {
        match self {
            Self::Static(text) => Cow::Borrowed(text),
            Self::Computed(build) => Cow::Owned(build()),
        }
    }
}

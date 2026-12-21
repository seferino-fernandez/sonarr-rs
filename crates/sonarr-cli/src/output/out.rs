//! The stdout writer, with the table width and colour its terminal allows.

use std::io::{self, Write};

use sonarr_core::env::Env;

/// How wide a table may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableWidth {
    /// Columns shrink so the table fits the terminal: this many columns, or
    /// the width of the process's terminal when `None`.
    Terminal(Option<u16>),
    /// Columns are as wide as their content, so piped output never wraps.
    Unlimited,
}

/// The CLI's stdout: every format writes through it.
pub(crate) struct Out<'a> {
    inner: &'a mut dyn Write,
    width: TableWidth,
    color: bool,
}

impl<'a> Out<'a> {
    /// Writes to `inner`, laying tables out for `width` and styling cards when `color`.
    pub(crate) fn new(inner: &'a mut dyn Write, width: TableWidth, color: bool) -> Self {
        Self {
            inner,
            width,
            color,
        }
    }

    /// Writes to `inner` with the width and colour a stream that `is_terminal`
    /// gets under `env`.
    pub(crate) fn for_stream(inner: &'a mut dyn Write, is_terminal: bool, env: &impl Env) -> Self {
        let width = if is_terminal {
            TableWidth::Terminal(None)
        } else {
            TableWidth::Unlimited
        };
        Self::new(inner, width, use_color(env, is_terminal))
    }

    /// How wide a table may be.
    pub(crate) fn width(&self) -> TableWidth {
        self.width
    }

    /// Whether detail cards carry ANSI styling.
    pub(crate) fn color(&self) -> bool {
        self.color
    }
}

impl Write for Out<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.inner.write(bytes)
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.inner.write_all(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Whether to colour a stream: `NO_COLOR` turns colour off, `CLICOLOR_FORCE`
/// turns it on, `CLICOLOR=0` turns it off, and otherwise a terminal that is not
/// `TERM=dumb` gets colour.
pub(crate) fn use_color(env: &impl Env, is_terminal: bool) -> bool {
    let set = |key: &str| env.get(key).is_some_and(|value| !value.is_empty());
    if set("NO_COLOR") {
        return false;
    }
    if env
        .get("CLICOLOR_FORCE")
        .is_some_and(|value| !value.is_empty() && value != "0")
    {
        return true;
    }
    if env.get("CLICOLOR").as_deref() == Some("0") {
        return false;
    }
    is_terminal && env.get("TERM").as_deref() != Some("dumb")
}

#[cfg(test)]
mod tests {
    use sonarr_core::env::MapEnv;

    use super::*;

    #[test]
    fn colour_follows_the_terminal_and_the_colour_variables() {
        let cases = [
            (MapEnv::new(), true, true),
            (MapEnv::new(), false, false),
            (MapEnv::new().with("TERM", "dumb"), true, false),
            (MapEnv::new().with("NO_COLOR", "1"), true, false),
            (MapEnv::new().with("NO_COLOR", ""), true, true),
            (MapEnv::new().with("CLICOLOR_FORCE", "1"), false, true),
            (MapEnv::new().with("CLICOLOR_FORCE", "0"), false, false),
            (
                MapEnv::new()
                    .with("CLICOLOR_FORCE", "1")
                    .with("NO_COLOR", "1"),
                true,
                false,
            ),
            (MapEnv::new().with("CLICOLOR", "0"), true, false),
        ];
        for (env, is_terminal, expected) in cases {
            assert_eq!(
                use_color(&env, is_terminal),
                expected,
                "{env:?} {is_terminal}"
            );
        }
    }

    #[test]
    fn a_terminal_gets_terminal_width() {
        let mut sink = Vec::new();
        let out = Out::for_stream(&mut sink, true, &MapEnv::new());
        assert_eq!(out.width(), TableWidth::Terminal(None));
        assert!(out.color());
    }

    #[test]
    fn writes_reach_the_inner_stream() {
        let mut sink = Vec::new();
        let mut out = Out::for_stream(&mut sink, false, &MapEnv::new());
        assert_eq!(out.write(b"abc").unwrap(), 3);
        out.write_all(b"de").unwrap();
        out.flush().unwrap();
        assert_eq!(sink, b"abcde");
    }

    #[test]
    fn a_stream_that_is_not_a_terminal_gets_unlimited_width() {
        let mut sink = Vec::new();
        let out = Out::for_stream(&mut sink, false, &MapEnv::new());
        assert_eq!(out.width(), TableWidth::Unlimited);
        assert!(!out.color());
    }
}

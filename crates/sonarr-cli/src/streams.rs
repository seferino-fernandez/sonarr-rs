//! Standard streams that know whether they are a terminal.

use std::io::{self, IsTerminal, Read, Write};

/// An output stream handed to [`run`](crate::run).
///
/// Whether it is a terminal decides table width and colour, so a caller that
/// captures output in memory gets the same bytes on every machine.
pub trait Output: Write {
    /// Whether the stream is an interactive terminal.
    fn is_terminal(&self) -> bool {
        false
    }
}

impl Output for Vec<u8> {}

impl Output for io::Sink {}

/// The input stream handed to [`run`](crate::run).
///
/// A destructive command asks for confirmation only when standard input is
/// an interactive terminal; otherwise it needs `--yes`.
pub trait Input: Read {
    /// Whether the stream is an interactive terminal.
    fn is_terminal(&self) -> bool {
        false
    }
}

impl Input for &[u8] {}

impl Input for io::Empty {}

/// The three standard streams a run writes to and reads from.
#[derive(Debug)]
pub struct Stdio<'a, O, E, I> {
    /// Standard output: the command's result.
    pub out: &'a mut O,
    /// Standard error: diagnostics, prompts and log lines.
    pub err: &'a mut E,
    /// Standard input: JSON input and confirmation answers.
    pub stdin: &'a mut I,
}

/// A stream that asks the operating system whether it is a terminal, such as
/// `Terminal(std::io::stdout().lock())`.
#[derive(Debug)]
pub struct Terminal<W>(pub W);

impl<W: Write> Write for Terminal<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.0.write_all(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<W: Write + IsTerminal> Output for Terminal<W> {
    fn is_terminal(&self) -> bool {
        self.0.is_terminal()
    }
}

impl<R: Read> Read for Terminal<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

impl<R: Read + IsTerminal> Input for Terminal<R> {
    fn is_terminal(&self) -> bool {
        self.0.is_terminal()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_never_a_terminal() {
        assert!(!Output::is_terminal(&Vec::new()));
        assert!(!Output::is_terminal(&io::sink()));
        assert!(!Input::is_terminal(&&b""[..]));
        assert!(!Input::is_terminal(&io::empty()));
    }

    #[cfg(unix)]
    #[test]
    fn a_device_that_is_not_a_terminal_is_not_one() {
        let null = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/null")
            .unwrap();
        assert!(!Input::is_terminal(&Terminal(null.try_clone().unwrap())));
        assert!(!Output::is_terminal(&Terminal(null)));
    }

    // The master side of a pseudo-terminal is itself a terminal.
    #[cfg(unix)]
    #[test]
    fn a_pseudo_terminal_is_a_terminal() {
        let master = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/ptmx")
            .unwrap();
        assert!(Input::is_terminal(&Terminal(master.try_clone().unwrap())));
        assert!(Output::is_terminal(&Terminal(master)));
    }

    #[test]
    fn reads_come_from_the_wrapped_stream() {
        let mut terminal = Terminal(&b"typed"[..]);
        let mut text = String::new();
        terminal.read_to_string(&mut text).unwrap();
        assert_eq!(text, "typed");
    }

    #[test]
    fn writes_reach_the_wrapped_stream() {
        let mut terminal = Terminal(io::BufWriter::new(Vec::new()));
        assert_eq!(terminal.write(b"ab").unwrap(), 2);
        terminal.write_all(b"c").unwrap();
        assert_eq!(terminal.0.get_ref(), b"");
        terminal.flush().unwrap();
        assert_eq!(terminal.0.get_ref(), b"abc");
    }
}

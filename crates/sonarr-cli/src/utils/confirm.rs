//! Asking before a destructive command runs.

use std::io::{Read, Write};

use crate::error::{CliError, Result};

/// Lets the command at `path` run when it is not destructive, when `yes` is
/// set, or when the user answers `y` on the terminal `stdin`; otherwise
/// refuses it as a usage error before anything is sent.
pub(crate) fn confirm(
    path: &str,
    yes: bool,
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
    err: &mut dyn Write,
) -> Result<()> {
    let Some(crate::tree::Found { policy, about, .. }) = crate::tree::operation(path) else {
        return Ok(());
    };
    if policy.destructive != Some(true) || yes {
        return Ok(());
    }
    if !stdin_is_terminal {
        return Err(CliError::Usage(format!(
            "`sonarr {path}` is destructive; pass --yes to run it without a terminal to confirm on"
        )));
    }
    write!(err, "{about}: run `sonarr {path}`? [y/N] ")?;
    err.flush()?;
    let answer = read_line(stdin)?;
    if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err(CliError::Usage(format!("`sonarr {path}` not confirmed")))
    }
}

/// Reads up to the end of the line, one byte at a time so nothing past the
/// answer is consumed.
fn read_line(stdin: &mut dyn Read) -> std::io::Result<String> {
    let mut line = Vec::new();
    let mut byte = [0];
    while stdin.read(&mut byte)? == 1 && &byte != b"\n" {
        line.extend_from_slice(&byte);
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_ends_at_the_newline_and_leaves_the_rest() {
        let mut stdin = &b"y\nrest"[..];
        assert_eq!(read_line(&mut stdin).unwrap(), "y");
        assert_eq!(stdin, b"rest");
        assert_eq!(read_line(&mut &b"no newline"[..]).unwrap(), "no newline");
    }
}

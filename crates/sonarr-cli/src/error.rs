//! What can stop a command, the exit status each failure maps to, and how it is reported.

use std::fmt;
use std::io::{self, Write};

use sonarr_core::models::CommandId;

use crate::output::visible;

/// Specializes [`std::result::Result`] with [`CliError`].
pub(crate) type Result<T, E = CliError> = std::result::Result<T, E>;

/// Why a command did not finish with exit status 0.
#[derive(Debug)]
#[non_exhaustive]
pub enum CliError {
    /// The command line asks for something the command cannot do. Exit status 2.
    Usage(String),
    /// Sonarr, the configuration or the client failed. Exit status 1.
    Core(sonarr_core::Error),
    /// Input read from a file or stdin cannot be used. Exit status 1.
    Input {
        /// Where the input came from, such as `stdin` or `file 'series.json'`.
        source_name: String,
        /// Why it cannot be used.
        reason: String,
    },
    /// A check ran and reported a failure. Exit status 3.
    CheckFailed {
        /// What failed.
        summary: String,
    },
    /// Sonarr queued the work and runs it in the background. Exit status 4.
    Queued {
        /// The queued commands, to follow with `sonarr commands get`.
        command_ids: Vec<CommandId>,
    },
    /// Reading or writing a local stream or file failed. Exit status 1, or 0
    /// when stdout's reader went away.
    Io(io::Error),
}

impl CliError {
    /// The process exit status for this failure.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Io(error) if error.kind() == io::ErrorKind::BrokenPipe => 0,
            Self::Usage(_) => 2,
            Self::CheckFailed { .. } => 3,
            Self::Queued { .. } => 4,
            Self::Core(_) | Self::Input { .. } | Self::Io(_) => 1,
        }
    }

    /// Whether this failure is a closed stdout pipe, which ends a pipeline quietly.
    pub(crate) fn is_broken_pipe(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() == io::ErrorKind::BrokenPipe)
    }

    /// A command reached a handler that does not send it; its input is read
    /// and sent elsewhere.
    pub(crate) fn not_sent_here() -> Self {
        Self::Usage("this command is sent with its prepared input".to_owned())
    }

    /// Builds an [`CliError::Input`].
    pub(crate) fn input(source_name: impl Into<String>, reason: impl fmt::Display) -> Self {
        Self::Input {
            source_name: source_name.into(),
            reason: reason.to_string(),
        }
    }

    /// Writes `sonarr: <message>`, then each distinct cause on its own line,
    /// then, unless the command is `read_only`, a hint when Sonarr may have
    /// acted on a failed request.
    pub(crate) fn report(&self, read_only: bool, err: &mut dyn Write) -> io::Result<()> {
        let mut previous = self.to_string();
        writeln!(err, "sonarr: {}", visible(&previous))?;
        let mut next = std::error::Error::source(self);
        while let Some(cause) = next {
            // The cause of a partial bulk delete is boxed.
            let core = cause.downcast_ref::<sonarr_core::Error>().or_else(|| {
                cause
                    .downcast_ref::<Box<sonarr_core::Error>>()
                    .map(AsRef::as_ref)
            });
            let text = match core {
                // A core error's own text can quote a response body.
                Some(core) => core_text(core),
                None => cause.to_string(),
            };
            // A message that already embeds its cause's text is not repeated.
            if !previous.contains(&text) {
                writeln!(err, "  caused by: {}", visible(&text))?;
            }
            previous = text;
            next = cause.source();
        }
        if !read_only && matches!(self, Self::Core(error) if error.outcome_unknown()) {
            writeln!(
                err,
                "  hint: Sonarr may have applied the change; check its state before retrying"
            )?;
        }
        err.flush()
    }
}

/// The public message of `error`, then why Sonarr rejected the request when it
/// said so.
fn core_text(error: &sonarr_core::Error) -> String {
    let mut text = error.public_message().into_owned();
    if let Some(reason) = error.validation_message() {
        text.push_str(": ");
        text.push_str(&reason);
    }
    text
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) | Self::CheckFailed { summary: message } => f.write_str(message),
            Self::Core(error) => f.write_str(&core_text(error)),
            Self::Input {
                source_name,
                reason,
            } => write!(f, "{source_name}: {reason}"),
            Self::Queued { command_ids } => match command_ids.as_slice() {
                [] => f.write_str("Sonarr queued the work; follow it with `sonarr commands list`"),
                [id] => write!(
                    f,
                    "Sonarr queued command {id}; follow it with `sonarr commands get {id}`"
                ),
                ids => {
                    let ids = ids
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    write!(
                        f,
                        "Sonarr queued commands {ids}; follow them with `sonarr commands get <id>`"
                    )
                }
            },
            Self::Io(error) => write!(f, "I/O error: {error}"),
        }
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(error) => std::error::Error::source(error),
            Self::Usage(_)
            | Self::Input { .. }
            | Self::CheckFailed { .. }
            | Self::Queued { .. }
            | Self::Io(_) => None,
        }
    }
}

impl From<sonarr_core::Error> for CliError {
    fn from(error: sonarr_core::Error) -> Self {
        Self::Core(error)
    }
}

impl From<io::Error> for CliError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// An I/O failure while serializing stays that I/O error; any other
/// serialization failure becomes an [`io::ErrorKind::InvalidData`] error.
impl From<serde_json::Error> for CliError {
    fn from(error: serde_json::Error) -> Self {
        if error.is_io() {
            Self::Io(io::Error::from(error))
        } else {
            Self::Io(io::Error::new(io::ErrorKind::InvalidData, error))
        }
    }
}

impl From<sonarr_catalog::Failure> for CliError {
    fn from(failure: sonarr_catalog::Failure) -> Self {
        match failure {
            sonarr_catalog::Failure::Core(error) => Self::Core(error),
            sonarr_catalog::Failure::Serialize(error) => Self::from(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test_ids;

    fn reported(error: &CliError) -> String {
        let mut err = Vec::new();
        error.report(false, &mut err).unwrap();
        String::from_utf8(err).unwrap()
    }

    #[test]
    fn only_a_command_that_writes_hints_that_it_may_have_applied() {
        for error in [
            sonarr_core::testing::api_error(500, ""),
            sonarr_core::Error::Timeout {
                kind: sonarr_core::error::TimeoutKind::Request,
            },
        ] {
            let error = CliError::Core(error);
            assert!(reported(&error).contains("  hint: "), "{error}");
            let mut err = Vec::new();
            error.report(true, &mut err).unwrap();
            let read = String::from_utf8(err).unwrap();
            assert!(!read.contains("hint"), "{read}");
        }
    }

    #[test]
    fn exit_codes_follow_the_failure_kind() {
        let cases = [
            (CliError::Usage("bad".into()), 2),
            (CliError::Core(sonarr_core::Error::Authentication), 1),
            (CliError::input("stdin", "not JSON"), 1),
            (
                CliError::CheckFailed {
                    summary: "x".into(),
                },
                3,
            ),
            (
                CliError::Queued {
                    command_ids: vec![test_ids::id(3)],
                },
                4,
            ),
            (CliError::Io(io::ErrorKind::BrokenPipe.into()), 0),
            (CliError::Io(io::ErrorKind::StorageFull.into()), 1),
        ];
        for (error, code) in cases {
            assert_eq!(error.exit_code(), code, "{error:?}");
        }
    }

    #[test]
    fn a_two_level_cause_chain_prints_each_cause_once() {
        let inner = io::Error::new(io::ErrorKind::PermissionDenied, "disk says no");
        let outer = io::Error::other(Wrapper(inner));
        let error = CliError::Core(sonarr_core::Error::Io(outer));
        assert_eq!(
            reported(&error),
            "sonarr: I/O error: other error\n  caused by: wrapped write failed\n  caused by: disk says no\n"
        );
    }

    #[test]
    fn a_rejection_shows_sonarrs_reason_and_nothing_else_of_the_body() {
        let body = r#"[{"propertyName": "Path", "errorMessage": "Path is invalid at http://x/?apikey=hunter2", "attemptedValue": "SENTINEL"}]"#;
        let rejected = || sonarr_core::testing::api_error(400, body);
        let reason = "Sonarr API request failed with status 400: Path is invalid at http://x/?apikey=********";
        assert_eq!(
            reported(&CliError::Core(rejected())),
            format!("sonarr: {reason}\n")
        );
        let partial = CliError::Core(sonarr_core::Error::PartialBulkDelete {
            deleted_ids: vec![1],
            source: Box::new(rejected()),
        });
        let partial = reported(&partial);
        assert!(
            partial.contains(&format!("  caused by: {reason}\n")),
            "{partial}"
        );
    }

    #[test]
    fn control_characters_in_a_reason_are_shown_as_escapes() {
        let error = sonarr_core::testing::api_error(400, r#"{"message": "bad \u001b]0;x\u0007"}"#);
        assert_eq!(
            reported(&CliError::Core(error)),
            "sonarr: Sonarr API request failed with status 400: bad \\u{1b}]0;x\\u{7}\n"
        );
    }

    #[test]
    fn a_cause_already_in_the_message_is_not_repeated() {
        let error = CliError::Core(sonarr_core::Error::PartialBulkDelete {
            deleted_ids: vec![1],
            source: Box::new(sonarr_core::Error::Forbidden),
        });
        assert_eq!(
            reported(&error),
            format!(
                "sonarr: bulk delete failed after deleting ids [1]: {}\n  hint: Sonarr may have applied the change; check its state before retrying\n",
                sonarr_core::Error::Forbidden
            )
        );
    }

    #[test]
    fn queued_names_every_command() {
        let queued = |ids: &[i32]| CliError::Queued {
            command_ids: ids.iter().map(|id| test_ids::id(*id)).collect(),
        };
        assert_eq!(
            queued(&[]).to_string(),
            "Sonarr queued the work; follow it with `sonarr commands list`"
        );
        assert_eq!(
            queued(&[3]).to_string(),
            "Sonarr queued command 3; follow it with `sonarr commands get 3`"
        );
        assert_eq!(
            queued(&[3, 9]).to_string(),
            "Sonarr queued commands 3, 9; follow them with `sonarr commands get <id>`"
        );
    }

    /// An error whose message is its own and whose source is the wrapped error.
    #[derive(Debug)]
    struct Wrapper(io::Error);

    impl fmt::Display for Wrapper {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("wrapped write failed")
        }
    }

    impl std::error::Error for Wrapper {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }
}

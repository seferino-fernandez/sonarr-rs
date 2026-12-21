//! What a command produced, rendered once after the command returns.

use std::io::Write;

use super::receipt::Receipt;
use super::{Out, OutputFormat};
use crate::error::{CliError, Result};
use crate::utils::paging::PageMeta;

/// Renders a value the command already fetched; it owns or borrows that value.
pub(crate) type Rendered<'a> = Box<dyn FnOnce(OutputFormat, &mut Out<'_>) -> Result<()> + 'a>;

/// Renders a list under the table-mode paging footer it is handed.
pub(crate) type ListRendered<'a> =
    Box<dyn FnOnce(OutputFormat, Option<PageMeta>, &mut Out<'_>) -> Result<()> + 'a>;

/// A command's result. Handlers build one and never write; [`emit`] writes it.
pub(crate) enum Outcome<'a> {
    /// Several resources, with the paging footer a paged list prints in table mode.
    List {
        /// Writes the list.
        render: ListRendered<'a>,
        /// The page the list came from, when Sonarr paged it.
        footer: Option<PageMeta>,
    },
    /// One resource.
    Detail(Rendered<'a>),
    /// What a write did. A queued write ends with [`CliError::Queued`].
    Receipt(Receipt<'a>),
    /// Bytes written to stdout as is.
    Bytes(Vec<u8>),
    /// Another outcome followed by a hint for stderr, so stdout stays parseable.
    Noted {
        /// What goes to stdout.
        outcome: Box<Self>,
        /// What goes to stderr once stdout is flushed.
        note: String,
    },
    /// A check's result, which reported a failure: it is written, then the
    /// command ends with [`CliError::CheckFailed`].
    CheckFailed {
        /// What goes to stdout.
        outcome: Box<Self>,
        /// What failed.
        summary: String,
    },
}

impl<'a> Outcome<'a> {
    /// An unpaged list.
    pub(crate) fn list(render: impl FnOnce(OutputFormat, &mut Out<'_>) -> Result<()> + 'a) -> Self {
        Self::List {
            render: Box::new(move |format, _footer, out| render(format, out)),
            footer: None,
        }
    }

    /// One page of a paged list.
    pub(crate) fn paged(
        footer: PageMeta,
        render: impl FnOnce(OutputFormat, Option<PageMeta>, &mut Out<'_>) -> Result<()> + 'a,
    ) -> Self {
        Self::List {
            render: Box::new(render),
            footer: Some(footer),
        }
    }

    /// One resource.
    pub(crate) fn detail(
        render: impl FnOnce(OutputFormat, &mut Out<'_>) -> Result<()> + 'a,
    ) -> Self {
        Self::Detail(Box::new(render))
    }

    /// This outcome, then `note` on stderr.
    pub(crate) fn noted(self, note: impl Into<String>) -> Self {
        Self::Noted {
            outcome: Box::new(self),
            note: note.into(),
        }
    }

    /// This outcome, reported as a failed check when `failure` holds a summary.
    pub(crate) fn checked(self, failure: Option<String>) -> Self {
        match failure {
            Some(summary) => Self::CheckFailed {
                outcome: Box::new(self),
                summary,
            },
            None => self,
        }
    }
}

/// Writes `outcome` to `out` in `format`, and any note to `err` after flushing `out`.
///
/// # Errors
///
/// A write error, or the failure a failed check or a queued receipt ends with.
pub(crate) fn emit(
    outcome: Outcome<'_>,
    format: OutputFormat,
    out: &mut Out<'_>,
    err: &mut dyn Write,
) -> Result<()> {
    match outcome {
        Outcome::List { render, footer } => render(format, footer, out),
        Outcome::Detail(render) => render(format, out),
        Outcome::Receipt(receipt) => {
            receipt.render(format, out)?;
            match receipt.queued_commands() {
                Some(command_ids) => Err(CliError::Queued { command_ids }),
                None => Ok(()),
            }
        }
        Outcome::Bytes(bytes) => Ok(out.write_all(&bytes)?),
        Outcome::Noted { outcome, note } => {
            emit(*outcome, format, out, err)?;
            out.flush()?;
            Ok(writeln!(err, "{note}")?)
        }
        Outcome::CheckFailed { outcome, summary } => {
            emit(*outcome, format, out, err)?;
            Err(CliError::CheckFailed { summary })
        }
    }
}

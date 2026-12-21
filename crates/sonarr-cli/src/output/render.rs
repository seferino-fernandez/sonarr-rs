//! One writer boundary for resource output.

use super::csv::CsvWriter;
use super::{Out, OutputFormat, build_table, paging_footer};
use crate::error::Result;
use crate::utils::paging::PageMeta;
use serde::Serialize;
use sonarr_catalog::items::Items;
use std::borrow::Cow;
use std::io::Write;

/// A resource's JSON, CSV and table presentation.
/// Views borrow resources and preserve the differences between lists,
/// detail cards, schemas and command receipts.
pub(crate) trait Render {
    /// The value serialized for JSON output.
    type Data: Serialize + ?Sized;
    /// Borrows the value serialized for JSON output.
    fn data(&self) -> &Self::Data;
    /// Column names for this mode.
    fn headers(&self, _mode: OutputFormat) -> Vec<Cow<'_, str>> {
        Vec::new()
    }
    /// Builds cells, humanizing values only for table output.
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        Vec::new()
    }
    /// An empty table's message; absent means print the header-only table.
    fn empty_message(&self) -> Option<&str> {
        None
    }
    /// Optional single-resource table card, without its trailing newline.
    fn detail(&self, _color: bool) -> Result<Option<String>> {
        Ok(None)
    }
    /// Log files alone preserve raw text in both CSV and table modes.
    fn raw_text(&self) -> Option<&str> {
        None
    }
}

/// Emits a resource through the shared writer, propagating every write error.
pub(crate) fn emit<R: Render + ?Sized>(
    items: &R,
    format: OutputFormat,
    page: Option<PageMeta>,
    out: &mut Out<'_>,
) -> Result<()> {
    match format {
        OutputFormat::Json => {
            serde_json::to_writer_pretty(&mut *out, items.data())?;
            out.write_all(b"\n")?;
        }
        OutputFormat::Csv | OutputFormat::Table if items.raw_text().is_some() => {
            out.write_all(items.raw_text().unwrap_or_default().as_bytes())?;
            out.flush()?;
        }
        OutputFormat::Csv => {
            let headers = items.headers(format);
            // A resource with no fields at all has no columns to name.
            if !headers.is_empty() {
                let mut csv = CsvWriter::new(out);
                csv.row(headers.iter().map(Cow::as_ref))?;
                for row in items.rows(format) {
                    csv.row(row.iter().map(String::as_str))?;
                }
            }
        }
        OutputFormat::Table => {
            if let Some(detail) = items.detail(out.color())? {
                writeln!(out, "{detail}")?;
            } else {
                let rows = items.rows(format);
                if rows.is_empty()
                    && let Some(message) = items.empty_message()
                {
                    writeln!(out, "{message}")?;
                } else {
                    let headers = items.headers(format);
                    let headers: Vec<&str> = headers.iter().map(Cow::as_ref).collect();
                    writeln!(out, "{}", build_table(&headers, &rows, out.width()))?;
                }
                if !rows.is_empty()
                    && let Some(meta) = page
                {
                    writeln!(
                        out,
                        "{}",
                        paging_footer(meta.page, meta.page_size, meta.total, rows.len())
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// Writes `value` as pretty JSON, for a command whose output is JSON in every format.
pub(crate) fn write_json<T: Serialize + ?Sized>(value: &T, out: &mut Out<'_>) -> Result<()> {
    serde_json::to_writer_pretty(&mut *out, value)?;
    Ok(out.write_all(b"\n")?)
}

/// A page of records with its table and CSV presentation.
pub(crate) struct Paged<'a, T, V> {
    items: Items<&'a T>,
    view: &'a V,
}

impl<'a, T: Serialize, V: Render<Data = [T]>> Paged<'a, T, V> {
    pub(crate) fn new(
        view: &'a V,
        page: Option<i32>,
        page_size: Option<i32>,
        total_records: Option<i32>,
    ) -> Self {
        Self {
            items: Items::from(view.data().iter().collect::<Vec<_>>()).paged(
                page,
                page_size,
                total_records,
            ),
            view,
        }
    }
}

impl<'a, T: Serialize, V: Render> Render for Paged<'a, T, V> {
    type Data = Items<&'a T>;
    fn data(&self) -> &Self::Data {
        &self.items
    }
    fn headers(&self, mode: OutputFormat) -> Vec<Cow<'_, str>> {
        self.view.headers(mode)
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.view.rows(mode)
    }
    fn empty_message(&self) -> Option<&str> {
        self.view.empty_message()
    }
    fn detail(&self, color: bool) -> Result<Option<String>> {
        self.view.detail(color)
    }
    fn raw_text(&self) -> Option<&str> {
        self.view.raw_text()
    }
}

/// Adds a table detail card to a view.
pub(crate) struct Detail<R, F> {
    /// The view used for JSON and CSV.
    pub list: R,
    /// The resource's detail-card builder.
    pub card: F,
}

impl<R: Render, F: Fn(bool) -> String> Render for Detail<R, F> {
    type Data = R::Data;
    fn data(&self) -> &Self::Data {
        self.list.data()
    }
    fn headers(&self, mode: OutputFormat) -> Vec<Cow<'_, str>> {
        self.list.headers(mode)
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.list.rows(mode)
    }
    fn detail(&self, color: bool) -> Result<Option<String>> {
        Ok(Some((self.card)(color)))
    }
}

/// Preserves object-shaped JSON where a command's table and CSV reuse a list.
pub(crate) struct Object<'a, T, R> {
    /// The resource to serialize.
    pub value: &'a T,
    /// Its table and CSV representation.
    pub view: R,
}

impl<T: Serialize, R: Render> Render for Object<'_, T, R> {
    type Data = T;
    fn data(&self) -> &T {
        self.value
    }
    fn headers(&self, mode: OutputFormat) -> Vec<Cow<'_, str>> {
        self.view.headers(mode)
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.view.rows(mode)
    }
    fn detail(&self, color: bool) -> Result<Option<String>> {
        self.view.detail(color)
    }
    fn empty_message(&self) -> Option<&str> {
        self.view.empty_message()
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn write_errors_keep_their_io_kind() {
        struct Failing(io::ErrorKind);
        impl Write for Failing {
            fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
                Err(io::Error::from(self.0))
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::from(self.0))
            }
        }
        let receipt = super::super::receipt::Receipt::count("clear", 12);
        for format in [OutputFormat::Json, OutputFormat::Csv, OutputFormat::Table] {
            for kind in [
                io::ErrorKind::BrokenPipe,
                io::ErrorKind::StorageFull,
                io::ErrorKind::PermissionDenied,
            ] {
                let mut failing = Failing(kind);
                let mut out = Out::new(&mut failing, crate::output::TableWidth::Unlimited, false);
                let error = emit(&receipt, format, None, &mut out).unwrap_err();
                assert_eq!(error.is_broken_pipe(), kind == io::ErrorKind::BrokenPipe);
                assert!(
                    matches!(&error, crate::error::CliError::Io(io) if io.kind() == kind),
                    "{error:?}"
                );
            }
        }
    }
}

//! The output format chosen with `--output`.

/// Output format for CLI commands.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum OutputFormat {
    /// Human-readable table (default).
    Table,
    /// JSON (pretty-printed).
    Json,
    /// CSV with a header row.
    Csv,
}

impl OutputFormat {
    /// The value `--output` takes for this format.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }

    /// Whether cells should use human-readable table values.
    pub(crate) fn is_table(self) -> bool {
        matches!(self, Self::Table)
    }
}

impl OutputFormat {
    /// Fetches optional table decoration lazily; machine formats perform no request.
    pub(crate) async fn table_context<T, E>(
        self,
        future: impl Future<Output = Result<T, E>>,
    ) -> Option<T> {
        if self.is_table() {
            future.await.ok()
        } else {
            None
        }
    }
}

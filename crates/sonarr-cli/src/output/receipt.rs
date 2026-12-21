//! The shared receipt every `sonarr` mutation prints.

use serde::ser::{Serialize, SerializeMap, Serializer};

use sonarr_core::models::CommandId;

use super::OutputFormat;
use crate::error::Result;

/// What a mutation did, rendered according to the global `--output` flag so a
/// script can parse the result of a delete, grab, or retry as easily as a list.
///
/// The contract:
///
/// - **Id receipt** ([`Receipt::with_ids`], [`Receipt::queued`]): JSON
///   `{"operation": "<op>", "<noun>Ids": [<ids>], "count": <n>, "queued": <bool>}`;
///   CSV and table headers `Operation`, `<Noun> ID`, `Count`, `Queued`, one row
///   per id with `count` and `queued` repeated on each row.
/// - **Id-less receipt** ([`Receipt::count`]): JSON
///   `{"operation": "<op>", "count": <n>, "queued": false}`; CSV and table
///   headers `Operation`, `Count`, `Queued`, one row.
/// - **Release grab** ([`Receipt::release_grab`]): JSON
///   `{"operation": "grab", "guid": "<guid>", "indexerId": <n>, "queued": false}`;
///   CSV and table headers `Operation`, `GUID`, `Indexer ID`, `Queued`, one row.
///
/// `operation` is the subcommand name as typed (`delete`, `bulk-edit`, ...).
/// `count` is the number of ids affected, or the number of items submitted.
/// `queued` is true when Sonarr queued the work as a command that runs in the
/// background; the receipt then lists the command's id under `commandIds`.
/// `Queued` reads `Yes`/`No` in a table. JSON keys are camelCase and keep the
/// order above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Receipt<'a> {
    operation: &'a str,
    subject: Subject<'a>,
    queued: Option<Vec<CommandId>>,
}

/// What a [`Receipt`] reports beyond its operation.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Subject<'a> {
    /// The ids the operation touched; `noun` is the title-case column noun
    /// (`"Series"`, `"Queue Item"`).
    Ids { noun: &'a str, ids: Vec<i32> },
    /// Only a count (e.g. entries cleared).
    Count(usize),
    /// A grabbed release.
    Release {
        guid: &'a str,
        indexer_id: sonarr_core::models::IndexerId,
    },
}

impl<'a> Receipt<'a> {
    /// An id receipt: `count` is `ids.len()`. `noun` is the title-case noun of
    /// the command group (`"Episode File"`), which names both the CSV/table
    /// column (`Episode File ID`) and the JSON key (`episodeFileIds`).
    pub(crate) fn with_ids<I: Copy + Into<i32>>(
        operation: &'a str,
        noun: &'a str,
        ids: &[I],
    ) -> Self {
        Self {
            operation,
            subject: Subject::Ids {
                noun,
                ids: ids.iter().map(|id| (*id).into()).collect(),
            },
            queued: None,
        }
    }

    /// A receipt for work Sonarr queued as `command`; Sonarr names the
    /// command's id unless its answer left it out.
    pub(crate) fn queued(operation: &'a str, command: Option<CommandId>) -> Self {
        let commands: Vec<CommandId> = command.into_iter().collect();
        Self {
            queued: Some(commands.clone()),
            ..Self::with_ids(operation, "Command", &commands)
        }
    }

    /// The commands Sonarr queued, when it queued the work.
    pub(crate) fn queued_commands(&self) -> Option<Vec<CommandId>> {
        self.queued.clone()
    }

    /// An id-less receipt carrying only a count.
    pub(crate) fn count(operation: &'a str, count: usize) -> Self {
        Self {
            operation,
            subject: Subject::Count(count),
            queued: None,
        }
    }

    /// The `releases grab` receipt.
    pub(crate) fn release_grab(guid: &'a str, indexer_id: sonarr_core::models::IndexerId) -> Self {
        Self {
            operation: "grab",
            subject: Subject::Release { guid, indexer_id },
            queued: None,
        }
    }

    /// Emits the receipt through `Out` in `output` format via [`super::emit`].
    pub(crate) fn render(
        &self,
        output: OutputFormat,
        out: &mut crate::output::Out<'_>,
    ) -> Result<()> {
        super::emit(self, output, None, out)
    }

    /// The CSV/table header row.
    fn headers(&self) -> Vec<String> {
        let mut headers = match &self.subject {
            Subject::Ids { noun, .. } => vec![
                "Operation".to_string(),
                format!("{noun} ID"),
                "Count".to_string(),
            ],
            Subject::Count(_) => vec!["Operation".to_string(), "Count".to_string()],
            Subject::Release { .. } => vec![
                "Operation".to_string(),
                "GUID".to_string(),
                "Indexer ID".to_string(),
            ],
        };
        headers.push("Queued".to_string());
        headers
    }

    /// The CSV/table data rows; `Queued` reads `Yes`/`No` in a table.
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let operation = self.operation.to_string();
        let queued = super::flag(Some(&self.queued.is_some()), mode.is_table());
        let mut rows = match &self.subject {
            Subject::Ids { ids, .. } => {
                let count = ids.len().to_string();
                ids.iter()
                    .map(|id| vec![operation.clone(), id.to_string(), count.clone()])
                    .collect()
            }
            Subject::Count(count) => vec![vec![operation, count.to_string()]],
            Subject::Release { guid, indexer_id } => {
                vec![vec![operation, guid.to_string(), indexer_id.to_string()]]
            }
        };
        for row in &mut rows {
            row.push(queued.clone());
        }
        rows
    }
}

impl Serialize for Receipt<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("operation", self.operation)?;
        match &self.subject {
            Subject::Ids { noun, ids } => {
                map.serialize_entry(&ids_key(noun), ids)?;
                map.serialize_entry("count", &ids.len())?;
            }
            Subject::Count(count) => map.serialize_entry("count", count)?,
            Subject::Release { guid, indexer_id } => {
                map.serialize_entry("guid", guid)?;
                map.serialize_entry("indexerId", indexer_id)?;
            }
        }
        map.serialize_entry("queued", &self.queued.is_some())?;
        map.end()
    }
}

/// The camelCase JSON ids key for a title-case noun: `"Remote Path Mapping"`
/// becomes `"remotePathMappingIds"`.
fn ids_key(noun: &str) -> String {
    let mut key = String::new();
    for (index, word) in noun.split_whitespace().enumerate() {
        if index == 0 {
            key.push_str(&word.to_lowercase());
        } else {
            key.push_str(word);
        }
    }
    key.push_str("Ids");
    key
}

impl super::Render for Receipt<'_> {
    type Data = Self;
    fn data(&self) -> &Self {
        self
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        self.headers().into_iter().map(Into::into).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        self.rows(mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(receipt: &Receipt<'_>) -> serde_json::Value {
        serde_json::to_value(receipt).expect("receipt serializes")
    }

    /// The receipt's CSV text, as `render(OutputFormat::Csv)` writes it.
    fn csv(receipt: &Receipt<'_>) -> String {
        let headers = receipt.headers();
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        csv_lines(&headers, &receipt.rows(OutputFormat::Csv)).join("\n")
    }

    fn csv_lines(headers: &[&str], rows: &[Vec<String>]) -> Vec<String> {
        let mut bytes = Vec::new();
        let mut writer = crate::output::csv::CsvWriter::new(&mut bytes);
        writer.row(headers.iter().copied()).unwrap();
        for row in rows {
            writer.row(row.iter().map(String::as_str)).unwrap();
        }
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The receipt's table text, as `render(OutputFormat::Table)` writes it.
    fn table(receipt: &Receipt<'_>) -> String {
        let headers = receipt.headers();
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        crate::output::build_table(
            &headers,
            &receipt.rows(OutputFormat::Table),
            crate::output::TableWidth::Terminal(Some(120)),
        )
        .to_string()
    }

    /// Asserts each table line's cells, ignoring borders and padding.
    fn assert_table_cells(table: &str, expected: &[&[&str]]) {
        let cells: Vec<Vec<&str>> = table
            .lines()
            .filter(|line| line.starts_with('|') && !line.contains("--"))
            .map(|line| {
                line.trim_matches('|')
                    .split('|')
                    .map(str::trim)
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(cells, expected, "table:\n{table}");
    }

    #[test]
    fn bulk_receipt_has_camel_case_json_and_one_row_per_series() {
        let ids = [4, 9];
        let receipt = Receipt::with_ids("bulk-edit", "Series", &ids);
        assert_eq!(
            json(&receipt),
            serde_json::json!({
                "operation": "bulk-edit",
                "seriesIds": [4, 9],
                "count": 2,
                "queued": false,
            })
        );
        assert_eq!(
            receipt.rows(OutputFormat::Csv),
            vec![
                vec!["bulk-edit", "4", "2", "false"],
                vec!["bulk-edit", "9", "2", "false"],
            ]
        );
    }

    #[test]
    fn id_receipt_renders_json_csv_and_table_shapes() {
        let ids = [3, 4, 7];
        let receipt = Receipt::with_ids("bulk-delete", "Queue Item", &ids);
        assert_eq!(
            serde_json::to_string(&receipt).expect("receipt serializes"),
            r#"{"operation":"bulk-delete","queueItemIds":[3,4,7],"count":3,"queued":false}"#
        );
        assert_eq!(
            csv(&receipt),
            "Operation,Queue Item ID,Count,Queued\nbulk-delete,3,3,false\nbulk-delete,4,3,false\nbulk-delete,7,3,false"
        );
        assert_table_cells(
            &table(&receipt),
            &[
                &["Operation", "Queue Item ID", "Count", "Queued"],
                &["bulk-delete", "3", "3", "No"],
                &["bulk-delete", "4", "3", "No"],
                &["bulk-delete", "7", "3", "No"],
            ],
        );
    }

    #[test]
    fn id_less_receipt_drops_the_ids_key_and_column() {
        let receipt = Receipt::count("clear", 12);
        assert_eq!(
            serde_json::to_string(&receipt).expect("receipt serializes"),
            r#"{"operation":"clear","count":12,"queued":false}"#
        );
        assert_eq!(csv(&receipt), "Operation,Count,Queued\nclear,12,false");
        assert_table_cells(
            &table(&receipt),
            &[&["Operation", "Count", "Queued"], &["clear", "12", "No"]],
        );
    }

    #[test]
    fn release_grab_receipt_carries_guid_and_indexer_id() {
        let receipt = Receipt::release_grab("abc-123", crate::utils::test_ids::id(4));
        assert_eq!(
            serde_json::to_string(&receipt).expect("receipt serializes"),
            r#"{"operation":"grab","guid":"abc-123","indexerId":4,"queued":false}"#
        );
        assert_eq!(
            csv(&receipt),
            "Operation,GUID,Indexer ID,Queued\ngrab,abc-123,4,false"
        );
        assert_table_cells(
            &table(&receipt),
            &[
                &["Operation", "GUID", "Indexer ID", "Queued"],
                &["grab", "abc-123", "4", "No"],
            ],
        );
    }

    #[test]
    fn queued_receipt_lists_the_command_and_says_queued() {
        let receipt = Receipt::queued("rss-sync", Some(crate::utils::test_ids::id(12)));
        assert_eq!(
            serde_json::to_string(&receipt).expect("receipt serializes"),
            r#"{"operation":"rss-sync","commandIds":[12],"count":1,"queued":true}"#
        );
        assert_eq!(
            csv(&receipt),
            "Operation,Command ID,Count,Queued\nrss-sync,12,1,true"
        );
        assert_table_cells(
            &table(&receipt),
            &[
                &["Operation", "Command ID", "Count", "Queued"],
                &["rss-sync", "12", "1", "Yes"],
            ],
        );
        assert_eq!(
            receipt.queued_commands(),
            Some(vec![crate::utils::test_ids::id(12)])
        );
        assert_eq!(Receipt::count("clear", 1).queued_commands(), None);
    }

    #[test]
    fn ids_key_camel_cases_multi_word_nouns() {
        assert_eq!(ids_key("Series"), "seriesIds");
        assert_eq!(ids_key("Episode File"), "episodeFileIds");
        assert_eq!(ids_key("Remote Path Mapping"), "remotePathMappingIds");
    }
}

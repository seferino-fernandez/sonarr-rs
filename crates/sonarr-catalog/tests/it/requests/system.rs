use serde_json::json;
use sonarr_catalog::ops::backups::RestoreSource;
use sonarr_catalog::ops::logs::LogFileRequest;
use sonarr_catalog::ops::{Page, backups, indexer_flags, languages, logs, system};
use sonarr_core::models::{LogLevel, SortDirection};
use sonarr_core::requests::Paging;
use sonarr_core::testing::Canned;

use super::harness::{Row, delete, get, id, post, row, row_each};

/// A page that sets every paging field, so their order is pinned.
pub(crate) fn paging() -> Paging {
    Paging {
        page: Some(2),
        page_size: Some(25),
        sort_key: Some("date".to_owned()),
        sort_direction: Some(SortDirection::Descending),
    }
}

/// The query pairs of [`paging`], in order.
pub(crate) const PAGING: [(&str, &str); 4] = [
    ("page", "2"),
    ("pageSize", "25"),
    ("sortKey", "date"),
    ("sortDirection", "descending"),
];

pub(crate) fn rows() -> Vec<Row> {
    vec![
        row::<system::Status>((), [get("/api/v3/system/status")]),
        row::<system::ApiInfo>((), [get("/api").reply(json!({"current": "v3"}))]),
        row::<system::Health>((), [get("/api/v3/health").list()]),
        row::<system::DiskSpace>((), [get("/api/v3/diskspace").list()]),
        row::<system::Restart>((), [post("/api/v3/system/restart")]),
        row::<system::Shutdown>((), [post("/api/v3/system/shutdown")]),
        row::<system::Tasks>((), [get("/api/v3/system/task").list()]),
        row::<system::Task>(
            id(3),
            [get("/api/v3/system/task/{id}").at("/api/v3/system/task/3")],
        ),
        row::<system::Updates>((), [get("/api/v3/update").list()]),
        row::<logs::List>(
            Page {
                paging: paging(),
                query: Some(LogLevel::Warn),
            },
            [get("/api/v3/log").query(&[PAGING.as_slice(), &[("level", "warn")]].concat())],
        ),
        row_each::<logs::SourceFiles, 2>([
            (logs::Source::App, vec![get("/api/v3/log/file").list()]),
            (
                logs::Source::Update,
                vec![get("/api/v3/log/file/update").list()],
            ),
        ]),
        row_each::<logs::SourceFile, 2>([
            (
                (
                    logs::Source::App,
                    LogFileRequest {
                        filename: None,
                        tail: Some(1),
                    },
                ),
                vec![
                    get("/api/v3/log/file").reply(json!([{"filename": "sonarr.txt"}])),
                    get("/api/v3/log/file/{filename}")
                        .at("/api/v3/log/file/sonarr.txt")
                        .reply_with(Canned::text(200, "one\ntwo\n")),
                ],
            ),
            (
                (
                    logs::Source::Update,
                    LogFileRequest {
                        filename: Some("upgrade 1.txt".to_owned()),
                        tail: None,
                    },
                ),
                vec![
                    get("/api/v3/log/file/update/{filename}")
                        .at("/api/v3/log/file/update/upgrade%201.txt")
                        .reply_with(Canned::text(200, "updated\n")),
                ],
            ),
        ]),
        row::<backups::List>((), [get("/api/v3/system/backup").list()]),
        row::<backups::Delete>(
            id(5),
            [delete("/api/v3/system/backup/{id}").at("/api/v3/system/backup/5")],
        ),
        row::<backups::Restore>(
            RestoreSource::Backup(id(5)),
            [post("/api/v3/system/backup/restore/{id}").at("/api/v3/system/backup/restore/5")],
        ),
        row::<languages::List>((), [get("/api/v3/language").list()]),
        row::<indexer_flags::List>((), [get("/api/v3/indexerflag").list()]),
    ]
}

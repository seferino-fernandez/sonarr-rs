//! Table and paging-footer helpers for list views.

use comfy_table::{ContentArrangement, Row, Table};

use super::{TableWidth, visible};

/// Builds the [`comfy_table`] table for a list view.
///
/// Each row is capped to one line: a cell longer than its column, or holding a
/// line break, ends in `…` instead of wrapping. With [`TableWidth::Unlimited`]
/// columns take their content's width, so only line breaks truncate. Control
/// characters are shown as escapes. The
/// `rows` strings are never altered, so CSV and JSON are unaffected.
pub(crate) fn build_table(headers: &[&str], rows: &[Vec<String>], width: TableWidth) -> Table {
    let mut table = Table::new();
    match width {
        TableWidth::Terminal(columns) => {
            table.set_content_arrangement(ContentArrangement::Dynamic);
            if let Some(columns) = columns {
                table.set_width(columns);
            }
        }
        TableWidth::Unlimited => {
            table.set_content_arrangement(ContentArrangement::Disabled);
        }
    }
    table.set_truncation_indicator("…");
    table.set_header(headers.iter().map(|header| visible(header)));
    for row in rows {
        let mut built = Row::from(row.iter().map(|cell| visible(cell)));
        built.max_height(1);
        table.add_row(built);
    }
    table
}

/// Footer line for one page of a paged list (table mode only).
///
/// `shown` is the row count on THIS page; `page`, `page_size`, and `total`
/// come from a `*PagingResource` envelope. Returns e.g.
/// `"Showing 1-20 of 199 · page 1/10"`. The range is derived from `shown`
/// (not page-size arithmetic) so a partial last page is exact. When
/// `page_size` is 0 the `/pages` suffix is omitted.
pub(crate) fn paging_footer(page: u32, page_size: u32, total: i32, shown: usize) -> String {
    let page_i = i64::from(page);
    let page_size_i = i64::from(page_size);
    let total_i = i64::from(total);
    let shown_i = i64::try_from(shown).unwrap_or(i64::MAX);

    let start = page_i
        .saturating_sub(1)
        .saturating_mul(page_size_i)
        .saturating_add(1);
    let end = start.saturating_add(shown_i).saturating_sub(1);

    if page_size > 0 {
        let total_pages = u32::try_from(total).unwrap_or(0).div_ceil(page_size);
        format!("Showing {start}-{end} of {total_i} · page {page_i}/{total_pages}")
    } else {
        format!("Showing {start}-{end} of {total_i} · page {page_i}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_first_page() {
        assert_eq!(
            paging_footer(1, 20, 199, 20),
            "Showing 1-20 of 199 · page 1/10"
        );
    }

    #[test]
    fn footer_last_partial_page() {
        assert_eq!(
            paging_footer(10, 20, 199, 19),
            "Showing 181-199 of 199 · page 10/10"
        );
    }

    #[test]
    fn footer_single_page() {
        assert_eq!(paging_footer(1, 20, 7, 7), "Showing 1-7 of 7 · page 1/1");
    }

    #[test]
    fn footer_page_size_zero_guarded() {
        // page_size 0 must not divide-by-zero and must omit the "/pages" suffix.
        let line = paging_footer(1, 0, 7, 7);
        assert_eq!(line, "Showing 1-7 of 7 · page 1");
        assert!(!line.contains('/'));
    }

    #[test]
    fn truncates_wide_cell_at_forced_width() {
        let headers = ["Name", "Path"];
        let rows = vec![vec![
            "Show".to_string(),
            "/very/long/library/path/that/will/not/fit/in/a/narrow/terminal/at/all".to_string(),
        ]];
        let rendered = build_table(&headers, &rows, TableWidth::Terminal(Some(40))).to_string();

        assert!(
            rendered.contains('…'),
            "expected an ellipsis in the truncated output, got:\n{rendered}"
        );
        for line in rendered.lines() {
            assert!(
                line.chars().count() <= 40,
                "line exceeds forced width 40: {line:?}"
            );
        }
    }

    #[test]
    fn no_truncation_when_content_fits() {
        let headers = ["Name", "Status"];
        let rows = vec![vec!["Show".to_string(), "Active".to_string()]];
        let rendered = build_table(&headers, &rows, TableWidth::Terminal(Some(120))).to_string();

        assert!(!rendered.contains('…'), "unexpected ellipsis:\n{rendered}");
        assert!(rendered.contains("Show"));
        assert!(rendered.contains("Active"));
    }

    #[test]
    fn truncation_indicator_is_single_char_ellipsis() {
        let headers = ["Path"];
        let rows = vec![vec![
            "/a/path/long/enough/to/require/truncation/in/a/narrow/column".to_string(),
        ]];
        let rendered = build_table(&headers, &rows, TableWidth::Terminal(Some(20))).to_string();

        assert!(rendered.contains('…'), "expected '…':\n{rendered}");
        assert!(
            !rendered.contains("..."),
            "indicator must be '…', not '...':\n{rendered}"
        );
    }
}

#[cfg(test)]
mod unlimited_tests {
    use super::*;

    #[test]
    fn unlimited_width_never_wraps_a_long_cell() {
        let long = "x".repeat(300);
        let rendered =
            build_table(&["Path"], &[vec![long.clone()]], TableWidth::Unlimited).to_string();
        assert!(rendered.contains(&long), "{rendered}");
        assert_eq!(rendered.lines().count(), 5, "{rendered}");
    }

    #[test]
    fn a_multi_line_cell_is_cut_to_one_line() {
        let rendered = build_table(
            &["Message"],
            &[vec!["first line\nsecond line".to_owned()]],
            TableWidth::Unlimited,
        )
        .to_string();
        assert!(!rendered.contains("second line"), "{rendered}");
        assert!(rendered.contains('…'), "{rendered}");
    }
}

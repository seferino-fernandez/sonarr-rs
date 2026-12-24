//! Vertical, sectioned detail rendering for single-resource (`get`) views.
//! A [`DetailView`] holds a title line plus ordered blocks (field groups and
//! sub-tables) and renders them to a string, optionally with ANSI color. Text is
//! made [`visible`] as it is added, so the only control characters in a rendered
//! view are its line breaks and its own colours.

use std::borrow::Cow;

use anstyle::{AnsiColor, Style};

use super::visible;

/// One renderable block within a [`DetailView`].
enum Block {
    /// Aligned `label`/`value` pairs under an optional heading.
    Fields {
        heading: Option<String>,
        rows: Vec<(String, String)>,
    },
    /// A titled sub-table with an optional separated footer (totals) row.
    Table {
        heading: Option<String>,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
        footer: Option<Vec<String>>,
    },
}

/// A reusable detail view: a title line (name + dim badges) plus blocks.
pub(crate) struct DetailView {
    title: String,
    badges: Vec<String>,
    blocks: Vec<Block>,
}

impl DetailView {
    /// Starts a detail view with the given title-line name.
    pub(crate) fn new(title: impl Into<String>) -> Self {
        Self {
            title: shown(title),
            badges: Vec::new(),
            blocks: Vec::new(),
        }
    }

    /// Appends a dim badge fragment to the title line.
    pub(crate) fn badge(&mut self, text: impl Into<String>) -> &mut Self {
        self.badges.push(shown(text));
        self
    }

    /// Appends a field group (aligned `label`/`value` rows) under an optional heading.
    pub(crate) fn fields(
        &mut self,
        heading: Option<&str>,
        rows: Vec<(String, String)>,
    ) -> &mut Self {
        self.blocks.push(Block::Fields {
            heading: heading.map(shown),
            rows: rows
                .into_iter()
                .map(|(label, value)| (shown(label), shown(value)))
                .collect(),
        });
        self
    }

    /// Appends a sub-table with `headers`, `rows`, and an optional `footer` row.
    pub(crate) fn table(
        &mut self,
        heading: Option<&str>,
        headers: &[&str],
        rows: Vec<Vec<String>>,
        footer: Option<Vec<String>>,
    ) -> &mut Self {
        self.blocks.push(Block::Table {
            heading: heading.map(shown),
            headers: headers.iter().copied().map(shown).collect(),
            rows: rows.into_iter().map(shown_cells).collect(),
            footer: footer.map(shown_cells),
        });
        self
    }

    /// Renders the whole view to a string with no trailing newline. With
    /// `color == false` no ANSI escapes are emitted (layout is exact/testable).
    pub(crate) fn render(&self, color: bool) -> String {
        let heading_style = Style::new().bold().fg_color(Some(AnsiColor::Cyan.into()));
        let badge_style = Style::new().dimmed();
        let mut lines: Vec<String> = Vec::new();

        let mut title = self.title.clone();
        for badge in &self.badges {
            title.push_str("   ");
            title.push_str(&styled(badge, badge_style, color));
        }
        lines.push(title);

        for block in &self.blocks {
            match block {
                Block::Fields { heading, rows } => {
                    if let Some(h) = heading {
                        lines.push(styled(h, heading_style, color));
                    }
                    let label_w = rows
                        .iter()
                        .map(|(label, _)| label.chars().count())
                        .max()
                        .unwrap_or(0);
                    for (label, value) in rows {
                        let pad = " ".repeat(label_w.saturating_sub(label.chars().count()));
                        lines.push(format!("  {label}{pad}  {value}"));
                    }
                }
                Block::Table {
                    heading,
                    headers,
                    rows,
                    footer,
                } => {
                    if let Some(h) = heading {
                        lines.push(styled(h, heading_style, color));
                    }
                    let widths = column_widths(headers, rows, footer.as_ref());
                    let header_line = render_cells(headers, &widths);
                    let trimmed = header_line.trim_end().to_string();
                    lines.push(format!("  {}", styled(&trimmed, heading_style, color)));
                    for row in rows {
                        lines.push(format!("  {}", render_cells(row, &widths).trim_end()));
                    }
                    if let Some(footer_row) = footer {
                        let rule_w = trimmed.chars().count();
                        lines.push(format!("  {}", "─".repeat(rule_w)));
                        lines.push(format!(
                            "  {}",
                            render_cells(footer_row, &widths).trim_end()
                        ));
                    }
                }
            }
        }

        lines.join("\n")
    }
}

/// `text` with its control characters made visible.
fn shown(text: impl Into<String>) -> String {
    let text = text.into();
    match visible(&text) {
        Cow::Borrowed(_) => text,
        Cow::Owned(escaped) => escaped,
    }
}

fn shown_cells(cells: Vec<String>) -> Vec<String> {
    cells.into_iter().map(shown).collect()
}

/// Wraps `text` in `style` when `color`, else returns it unchanged.
fn styled(text: &str, style: Style, color: bool) -> String {
    if color {
        format!("{}{text}{}", style.render(), style.render_reset())
    } else {
        text.to_string()
    }
}

/// Per-column display width = max `char` count across headers, rows, and footer.
fn column_widths(
    headers: &[String],
    rows: &[Vec<String>],
    footer: Option<&Vec<String>>,
) -> Vec<usize> {
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in rows.iter().chain(footer) {
        for (i, cell) in row.iter().enumerate() {
            if let Some(w) = widths.get_mut(i) {
                *w = (*w).max(cell.chars().count());
            }
        }
    }
    widths
}

/// Joins `cells` left-padded to `widths`, separated by two spaces.
fn render_cells(cells: &[String], widths: &[usize]) -> String {
    let mut line = String::new();
    for (i, cell) in cells.iter().enumerate() {
        let w = widths
            .get(i)
            .copied()
            .unwrap_or_else(|| cell.chars().count());
        let pad = " ".repeat(w.saturating_sub(cell.chars().count()));
        line.push_str(cell);
        line.push_str(&pad);
        line.push_str("  ");
    }
    line
}

/// Appends a `label`/`value` field only when `value` is non-empty.
pub(crate) fn push_field(fields: &mut Vec<(String, String)>, label: &str, value: String) {
    if !value.is_empty() {
        fields.push((label.to_string(), value));
    }
}

/// Joins the non-empty `parts` with a single space.
pub(crate) fn join_present(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .map(String::as_str)
        .collect::<Vec<&str>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_title_badges_and_fields_without_color() {
        let mut view = DetailView::new("BoJack Horseman (2014)");
        view.badge("Ended").badge("★ 8.8");
        view.fields(
            None,
            vec![
                ("Network".to_string(), "Netflix".to_string()),
                ("Runtime".to_string(), "26 min".to_string()),
            ],
        );
        let out = view.render(false);
        assert!(!out.contains('\u{1b}'), "no ANSI when color is off");
        assert!(out.contains("BoJack Horseman (2014)   Ended   ★ 8.8"));
        assert!(out.contains("  Network  Netflix"));
        assert!(out.contains("  Runtime  26 min"));
        assert!(!out.ends_with('\n'), "no trailing newline");
    }

    #[test]
    fn color_emits_ansi_only_when_enabled() {
        let mut view = DetailView::new("X");
        view.fields(Some("Details"), vec![("A".to_string(), "b".to_string())]);
        assert!(view.render(true).contains('\u{1b}'));
        assert!(!view.render(false).contains('\u{1b}'));
    }

    #[test]
    fn table_aligns_columns_and_renders_footer() {
        let mut view = DetailView::new("P");
        view.table(
            Some("Seasons"),
            &["#", "Files"],
            vec![
                vec!["1".to_string(), "12/12".to_string()],
                vec!["2".to_string(), "8/8".to_string()],
            ],
            Some(vec!["Total".to_string(), "20/20".to_string()]),
        );
        let out = view.render(false);
        assert!(out.contains("Seasons"));
        assert!(out.contains("Total"));
        assert!(out.contains('─'), "footer rule line present");
    }

    #[test]
    fn push_field_skips_empty_keeps_present() {
        let mut fields: Vec<(String, String)> = Vec::new();
        push_field(&mut fields, "A", "x".to_string());
        push_field(&mut fields, "B", String::new());
        assert_eq!(fields, vec![("A".to_string(), "x".to_string())]);
    }

    #[test]
    fn join_present_drops_empties_and_single_spaces() {
        assert_eq!(
            join_present(&["a".to_string(), String::new(), "b".to_string()]),
            "a b"
        );
        assert_eq!(join_present(&[String::new(), String::new()]), "");
    }
}

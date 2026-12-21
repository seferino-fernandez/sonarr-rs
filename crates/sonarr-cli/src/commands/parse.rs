//! `sonarr releases parse`: show how Sonarr parses a release title (read-only).

use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::releases;
use sonarr_core::SonarrClient;
use sonarr_core::models::{Language, ParseResource};

use crate::output::detail::DetailView;
use crate::output::{self, Outcome, OutputFormat, flat, opt};

/// clap value-parser rejecting an empty or whitespace-only release title, so
/// `sonarr releases parse ""` fails before any configuration or network access. The
/// title itself is passed through unchanged.
pub(crate) fn non_blank_title(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("release title must not be blank".to_string())
    } else {
        Ok(value.to_string())
    }
}

/// Runs `sonarr releases parse`: asks Sonarr to parse `title` (or `path`, when given)
/// and returns the result. Nothing is grabbed or changed.
pub(crate) async fn run(
    title: &str,
    path: Option<&str>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    let parsed = releases::Parse::call(client, (title.to_owned(), path.map(str::to_owned))).await?;
    Ok(Outcome::detail(move |format, out| {
        render(&parsed, format, out)
    }))
}

/// The labels of the `parse` card's fields, in order; CSV puts `Title` first.
const FIELDS: [&str; 8] = [
    "Series",
    "Series ID",
    "Season",
    "Episodes",
    "Quality",
    "Languages",
    "Release Group",
    "Custom Format Score",
];

/// The values of [`FIELDS`]: the matched series, season/episode numbers,
/// quality, languages, release group and custom-format score. A field Sonarr
/// did not return (an unparsed title, or no matching series) is empty.
fn field_values(parsed: &ParseResource) -> [String; 8] {
    let info = parsed.parsed_episode_info.as_ref();
    let series = parsed.series.as_ref();

    let episodes = info
        .and_then(|i| i.episode_numbers.as_ref())
        .map_or_default(|numbers| {
            numbers
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        });
    let quality = info
        .and_then(|i| i.quality.as_ref())
        .and_then(|q| q.quality.as_ref())
        .map_or_default(|q| flat(q.name.as_ref()));
    // The top-level languages are Sonarr's final pick; without a matched
    // series only the languages parsed from the title are returned.
    let languages = parsed
        .languages
        .as_ref()
        .or_else(|| info.and_then(|i| i.languages.as_ref()))
        .map_or_default(|languages| language_names(languages));
    [
        series.map_or_default(|s| flat(s.title.as_ref())),
        series.map_or_default(|s| opt(s.id.as_ref())),
        info.map_or_default(|i| opt(i.season_number.as_ref())),
        episodes,
        quality,
        languages,
        info.map_or_default(|i| flat(i.release_group.as_ref())),
        opt(parsed.custom_format_score.as_ref()),
    ]
}

/// Renders the `parse` detail card: the release title, then [`FIELDS`].
fn render_detail(parsed: &ParseResource, color: bool) -> String {
    let mut view = DetailView::new(flat(parsed.title.as_ref()));
    view.fields(
        None,
        FIELDS
            .iter()
            .map(|label| (*label).to_owned())
            .zip(field_values(parsed))
            .collect(),
    );
    view.render(color)
}

/// Joins the named languages with `", "`, skipping unnamed entries.
fn language_names(languages: &[Language]) -> String {
    languages
        .iter()
        .map(|l| flat(l.name.as_ref()))
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn render(
    parsed: &ParseResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&ParseView { parsed }, output, None, out)
}

struct ParseView<'a> {
    parsed: &'a ParseResource,
}
impl output::Render for ParseView<'_> {
    type Data = ParseResource;
    fn data(&self) -> &Self::Data {
        self.parsed
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        std::iter::once("Title")
            .chain(FIELDS)
            .map(std::borrow::Cow::Borrowed)
            .collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        vec![
            std::iter::once(flat(self.parsed.title.as_ref()))
                .chain(field_values(self.parsed))
                .collect(),
        ]
    }
    fn detail(&self, color: bool) -> crate::error::Result<Option<String>> {
        Ok(Some(render_detail(self.parsed, color)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLE: &str = "The.Expanse.S03E05.1080p.AMZN.WEB-DL.DDP5.1.H.264-NTb";

    fn parsed_episode_info() -> serde_json::Value {
        serde_json::json!({
            "releaseTitle": TITLE,
            "seriesTitle": "The Expanse",
            "quality": {
                "quality": {"id": 3, "name": "WEBDL-1080p", "source": "web", "resolution": 1080},
                "revision": {"version": 1, "real": 0, "isRepack": false}
            },
            "seasonNumber": 3,
            "episodeNumbers": [5],
            "absoluteEpisodeNumbers": [],
            "languages": [{"id": 1, "name": "English"}],
            "fullSeason": false,
            "releaseGroup": "NTb",
            "releaseType": "singleEpisode"
        })
    }

    fn full() -> ParseResource {
        serde_json::from_value(serde_json::json!({
            "title": TITLE,
            "parsedEpisodeInfo": parsed_episode_info(),
            "series": {"id": 12, "title": "The Expanse", "tvdbId": 280_619, "year": 2015},
            "episodes": [{"id": 845, "seriesId": 12, "seasonNumber": 3, "episodeNumber": 5, "title": "Triple Point"}],
            "languages": [{"id": 1, "name": "English"}],
            "customFormats": [{"id": 2, "name": "WEB Tier 01", "includeCustomFormatWhenRenaming": false, "specifications": []}],
            "customFormatScore": 1700
        }))
        .expect("full parse resource deserializes")
    }

    fn title_only() -> ParseResource {
        serde_json::from_value(serde_json::json!({"title": "Holiday Photos 2019"}))
            .expect("title-only parse resource deserializes")
    }

    fn without_series() -> ParseResource {
        serde_json::from_value(serde_json::json!({
            "title": TITLE,
            "parsedEpisodeInfo": parsed_episode_info()
        }))
        .expect("series-less parse resource deserializes")
    }

    /// The value printed for `label` in a rendered card, trimmed.
    fn card_value(card: &str, label: &str) -> String {
        card.lines()
            .find_map(|line| {
                let rest = line.trim_start().strip_prefix(label)?;
                rest.starts_with("  ").then(|| rest.trim().to_string())
            })
            .unwrap_or_else(|| panic!("card has no {label} row:\n{card}"))
    }

    #[test]
    fn card_renders_full_result() {
        let card = render_detail(&full(), false);
        assert!(
            card.starts_with(TITLE),
            "release title is the title line: {card}"
        );
        assert!(!card.contains('\u{1b}'), "no ANSI when color is off");
        assert_eq!(card_value(&card, "Series"), "The Expanse");
        assert_eq!(card_value(&card, "Series ID"), "12");
        assert_eq!(card_value(&card, "Season"), "3");
        assert_eq!(card_value(&card, "Episodes"), "5");
        assert_eq!(card_value(&card, "Quality"), "WEBDL-1080p");
        assert_eq!(card_value(&card, "Languages"), "English");
        assert_eq!(card_value(&card, "Release Group"), "NTb");
        assert_eq!(card_value(&card, "Custom Format Score"), "1700");
    }

    #[test]
    fn card_renders_title_only_result_with_empty_fields() {
        let card = render_detail(&title_only(), false);
        assert!(card.starts_with("Holiday Photos 2019"));
        for label in [
            "Series",
            "Series ID",
            "Season",
            "Episodes",
            "Quality",
            "Languages",
            "Release Group",
            "Custom Format Score",
        ] {
            assert_eq!(card_value(&card, label), "", "{label} is empty");
        }
    }

    #[test]
    fn card_renders_parsed_info_without_series() {
        let card = render_detail(&without_series(), false);
        assert_eq!(card_value(&card, "Series"), "");
        assert_eq!(card_value(&card, "Series ID"), "");
        assert_eq!(card_value(&card, "Season"), "3");
        assert_eq!(card_value(&card, "Episodes"), "5");
        assert_eq!(card_value(&card, "Quality"), "WEBDL-1080p");
        assert_eq!(card_value(&card, "Languages"), "English");
        assert_eq!(card_value(&card, "Custom Format Score"), "");
    }

    fn csv(parsed: &ParseResource) -> String {
        let mut text = Vec::new();
        render(
            parsed,
            OutputFormat::Csv,
            &mut output::Out::new(&mut text, output::TableWidth::Unlimited, false),
        )
        .expect("renders");
        String::from_utf8(text).expect("UTF-8")
    }

    #[test]
    fn csv_is_a_header_and_one_row_of_the_card_fields() {
        assert_eq!(
            csv(&full()),
            format!(
                "Title,Series,Series ID,Season,Episodes,Quality,Languages,Release Group,Custom Format Score\n\
                 {TITLE},The Expanse,12,3,5,WEBDL-1080p,English,NTb,1700\n"
            )
        );
    }

    #[test]
    fn csv_of_a_title_only_result_leaves_the_fields_empty() {
        assert!(
            csv(&title_only()).ends_with("\nHoliday Photos 2019,,,,,,,,\n"),
            "{}",
            csv(&title_only())
        );
    }

    #[test]
    fn blank_title_is_rejected_and_others_pass_through() {
        for blank in ["", "  \t"] {
            assert_eq!(
                non_blank_title(blank),
                Err("release title must not be blank".to_string())
            );
        }
        assert_eq!(non_blank_title(" A.Title ").as_deref(), Ok(" A.Title "));
    }
}

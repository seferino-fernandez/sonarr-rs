//! `sonarr quality-profiles`: quality profiles.

use std::io::Read;
use std::slice;

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::quality_profiles;
use sonarr_core::SonarrClient;
use sonarr_core::models::QualityProfileResource;

use crate::output::detail::DetailView;
use crate::output::receipt::Receipt;
use crate::output::{self, Outcome, OutputFormat, flag, flat, format, opt};
use crate::utils::input::read_json;

/// `quality-profiles` subcommands.
#[derive(Subcommand)]
pub(crate) enum QualityProfilesCommand {
    /// List all quality profiles.
    List,
    /// Show a single quality profile by id.
    Get {
        /// Quality profile id.
        id: sonarr_core::models::QualityProfileId,
    },
    /// Create a quality profile from a JSON file (or `-` for stdin).
    Create {
        /// Path to a JSON resource, or `-` to read stdin.
        source: String,
    },
    /// Replace a quality profile from JSON (must include its id); file or `-` for stdin.
    Update {
        /// Path to a JSON resource, or `-` to read stdin.
        source: String,
    },
    /// Delete a quality profile by id.
    Delete {
        /// Quality profile id.
        id: sonarr_core::models::QualityProfileId,
    },
    /// Print a server-built template profile (starting JSON for `create`).
    Schema,
}

/// A `quality-profiles` subcommand with its JSON input already read and parsed.
pub(crate) enum Request<'a> {
    /// `quality-profiles create`.
    Create(QualityProfileResource),
    /// `quality-profiles update`.
    Update(QualityProfileResource),
    /// A subcommand that reads no JSON input.
    Other(&'a QualityProfilesCommand),
}

/// Reads and parses a `quality-profiles` subcommand's JSON input, from `stdin`
/// for a `-` source. Runs before configuration is read, so malformed `SOURCE`
/// JSON fails without touching config or Sonarr.
pub(crate) fn prepare<'a>(
    command: &'a QualityProfilesCommand,
    stdin: &mut dyn Read,
) -> crate::error::Result<Request<'a>> {
    Ok(match command {
        QualityProfilesCommand::Create { source } => {
            Request::Create(read_json(source, "quality profile JSON", stdin)?)
        }
        QualityProfilesCommand::Update { source } => {
            Request::Update(read_json(source, "quality profile JSON", stdin)?)
        }
        other @ (QualityProfilesCommand::List
        | QualityProfilesCommand::Get { .. }
        | QualityProfilesCommand::Delete { .. }
        | QualityProfilesCommand::Schema) => Request::Other(other),
    })
}

/// Sends a prepared `quality-profiles` request and returns its result.
pub(crate) async fn run(
    request: Request<'_>,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match request {
        Request::Create(profile) => {
            let created = quality_profiles::Create::call(client, profile).await?;
            Outcome::detail(move |format, out| {
                output::emit(&profile_object(&created), format, None, out)
            })
        }
        Request::Update(profile) => {
            let updated = quality_profiles::Update::call(client, profile).await?;
            Outcome::detail(move |format, out| {
                output::emit(&profile_object(&updated), format, None, out)
            })
        }
        Request::Other(command) => run_command(command, client).await?,
    })
}

/// Runs a `quality-profiles` subcommand that reads no JSON input.
async fn run_command(
    command: &QualityProfilesCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    Ok(match command {
        QualityProfilesCommand::List => {
            let profiles = quality_profiles::List::call(client, ()).await?;
            Outcome::list(move |format, out| render_quality(&profiles, format, out))
        }
        QualityProfilesCommand::Get { id } => {
            let profile = quality_profiles::Get::call(client, *id).await?;
            Outcome::detail(move |format, out| render_quality_one(&profile, format, out))
        }
        QualityProfilesCommand::Delete { id } => {
            quality_profiles::Delete::call(client, *id).await?;
            Outcome::Receipt(Receipt::with_ids("delete", "Quality Profile", &[*id]))
        }
        QualityProfilesCommand::Schema => {
            let template = quality_profiles::Schema::call(client, ()).await?;
            // A profile template is nested (items/formatItems); always emit full JSON.
            Outcome::detail(move |_format, out| output::write_json(&template, out))
        }
        QualityProfilesCommand::Create { .. } | QualityProfilesCommand::Update { .. } => {
            return Err(crate::error::CliError::not_sent_here());
        }
    })
}

fn render_quality(
    profiles: &[QualityProfileResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&RenderQualityView { profiles }, output, None, out)
}

fn profile_object(profile: &QualityProfileResource) -> impl output::Render {
    output::Object {
        value: profile,
        view: RenderQualityView {
            profiles: slice::from_ref(profile),
        },
    }
}

/// Renders a single quality profile as a JSON object, a CSV row or a table detail card.
fn render_quality_one(
    profile: &QualityProfileResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(
        &output::Detail {
            list: profile_object(profile),
            card: |color| render_quality_detail(profile, color),
        },
        output,
        None,
        out,
    )
}

/// Resolves the profile `cutoff` id to a quality/group name, falling back to
/// the raw id when it cannot be matched.
fn cutoff_name(p: &QualityProfileResource) -> String {
    let Some(target) = p.cutoff else {
        return String::new();
    };
    if let Some(items) = p.items.as_ref() {
        for item in items {
            if item.id == Some(target)
                && let Some(name) = item.name.as_ref()
            {
                return name.clone();
            }
            if let Some(quality) = item.quality.as_ref()
                && quality.id == Some(target)
                && let Some(name) = quality.name.as_ref()
            {
                return name.clone();
            }
        }
    }
    target.to_string()
}

/// Names of the qualities/groups enabled (`allowed`) in the profile, in order.
fn allowed_qualities(p: &QualityProfileResource) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Some(items) = p.items.as_ref() {
        for item in items {
            if item.allowed != Some(true) {
                continue;
            }
            if let Some(name) = item.name.as_ref() {
                names.push(name.clone());
            } else if let Some(quality) = item.quality.as_ref()
                && let Some(name) = quality.name.as_ref()
            {
                names.push(name.clone());
            }
        }
    }
    names
}

/// Renders the rich `quality-profiles get` detail view.
fn render_quality_detail(p: &QualityProfileResource, color: bool) -> String {
    let mut view = DetailView::new(flat(p.name.as_ref()));
    let cutoff = cutoff_name(p);
    if !cutoff.is_empty() {
        view.badge(format!("cutoff {cutoff}"));
    }
    if let Some(upgrade) = p.upgrade_allowed {
        view.badge(if upgrade {
            "upgrades on"
        } else {
            "upgrades off"
        });
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    if let Some(v) = p.min_format_score {
        fields.push((
            "Min format score".to_string(),
            format::thousands(i64::from(v)),
        ));
    }
    if let Some(v) = p.cutoff_format_score {
        fields.push((
            "Cutoff format score".to_string(),
            format::thousands(i64::from(v)),
        ));
    }
    if let Some(v) = p.min_upgrade_format_score {
        fields.push((
            "Min upgrade score".to_string(),
            format::thousands(i64::from(v)),
        ));
    }
    if !fields.is_empty() {
        view.fields(None, fields);
    }

    let allowed = allowed_qualities(p);
    if !allowed.is_empty() {
        let rows: Vec<Vec<String>> = allowed.into_iter().map(|name| vec![name]).collect();
        view.table(Some("Allowed qualities"), &["Quality"], rows, None);
    }

    if let Some(formats) = p.format_items.as_ref() {
        let mut scored: Vec<(String, i32)> = formats
            .iter()
            .filter_map(|f| {
                let score = f.score.unwrap_or(0);
                if score == 0 {
                    return None;
                }
                let name = f.name.clone().unwrap_or_default();
                Some((name, score))
            })
            .collect();
        scored.sort_by_key(|b| std::cmp::Reverse(b.1));
        let hidden = formats.len().saturating_sub(scored.len());
        let heading = format!("Custom formats — {} scored, {hidden} hidden", scored.len());
        let rows: Vec<Vec<String>> = scored
            .iter()
            .map(|(name, score)| vec![name.clone(), format::thousands(i64::from(*score))])
            .collect();
        view.table(Some(heading.as_str()), &["Format", "Score"], rows, None);
    }

    view.render(color)
}

struct RenderQualityView<'a> {
    profiles: &'a [QualityProfileResource],
}
impl output::Render for RenderQualityView<'_> {
    type Data = [QualityProfileResource];
    fn data(&self) -> &Self::Data {
        self.profiles
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name", "UpgradeAllowed", "Cutoff"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let profiles = self.profiles;
        profiles
            .iter()
            .map(|p| {
                let cutoff = if mode.is_table() {
                    cutoff_name(p)
                } else {
                    opt(p.cutoff.as_ref())
                };
                vec![
                    opt(p.id.as_ref()),
                    flat(p.name.as_ref()),
                    flag(p.upgrade_allowed.as_ref(), mode.is_table()),
                    cutoff,
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No quality profiles.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonarr_core::models::{ProfileFormatItemResource, QualityProfileQualityItemResource};

    /// Builds the `quality-profiles list` rows via `Render::rows`. In table mode
    /// the `Cutoff` cell is resolved to a quality/group name via [`cutoff_name`];
    /// otherwise it stays the raw cutoff id so the csv contract is preserved.
    fn quality_rows(profiles: &[QualityProfileResource], mode: OutputFormat) -> Vec<Vec<String>> {
        output::Render::rows(&RenderQualityView { profiles }, mode)
    }

    fn profile() -> QualityProfileResource {
        QualityProfileResource {
            id: Some(crate::utils::test_ids::id(16)),
            name: Some("2160p Remux".to_string()),
            upgrade_allowed: Some(true),
            cutoff: Some(1001),
            items: Some(vec![QualityProfileQualityItemResource {
                id: Some(1001),
                name: Some("2160p Remux".to_string()),
                allowed: Some(true),
                ..Default::default()
            }]),
            min_format_score: Some(200_000),
            format_items: Some(vec![
                ProfileFormatItemResource {
                    format: Some(188),
                    name: Some("2160p Remux".to_string()),
                    score: Some(980_000),
                    ..Default::default()
                },
                ProfileFormatItemResource {
                    format: Some(34),
                    name: Some("x265".to_string()),
                    score: Some(0),
                    ..Default::default()
                },
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn quality_detail_resolves_cutoff_and_hides_zero_scores() {
        let out = render_quality_detail(&profile(), false);
        assert!(out.contains("2160p Remux"));
        assert!(
            out.contains("cutoff 2160p Remux"),
            "cutoff id resolved to name"
        );
        assert!(out.contains("upgrades on"));
        assert!(out.contains("200,000"), "min format score grouped");
        assert!(
            out.contains("980,000"),
            "non-zero custom format score shown"
        );
        assert!(
            out.contains("1 hidden"),
            "zero-score formats counted as hidden"
        );
        assert!(!out.contains("x265"), "zero-score format omitted from view");
        assert!(!out.contains('\u{1b}'));
    }

    #[test]
    fn cutoff_list_table_resolves_name() {
        let rows = quality_rows(&[profile()], OutputFormat::Table);
        assert_eq!(rows[0][3], "2160p Remux", "table cutoff resolves to name");
    }

    #[test]
    fn cutoff_list_csv_keeps_raw_id() {
        let rows = quality_rows(&[profile()], OutputFormat::Csv);
        assert_eq!(rows[0][3], "1001", "csv cutoff stays the raw id (contract)");
    }
}

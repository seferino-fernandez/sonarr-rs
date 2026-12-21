//! `sonarr updates`: list available application updates.

use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::system;
use sonarr_core::SonarrClient;

use crate::output::{self, Outcome, OutputFormat, flag, flat, format};

/// Lists available updates.
pub(crate) async fn run(client: &SonarrClient) -> crate::error::Result<Outcome<'static>> {
    let updates = system::Updates::call(client, ()).await?;
    Ok(Outcome::list(move |format, out| {
        render(&updates, format, out)
    }))
}

fn render(
    updates: &[sonarr_core::models::UpdateResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&UpdateView { updates }, output, None, out)
}

struct UpdateView<'a> {
    updates: &'a [sonarr_core::models::UpdateResource],
}
impl output::Render for UpdateView<'_> {
    type Data = [sonarr_core::models::UpdateResource];
    fn data(&self) -> &Self::Data {
        self.updates
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["Version", "Branch", "Released", "Installed", "Latest"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, mode: OutputFormat) -> Vec<Vec<String>> {
        let updates = self.updates;
        updates
            .iter()
            .map(|u| {
                let released = if mode.is_table() {
                    format::datetime_opt(u.release_date.as_ref())
                } else {
                    format::rfc3339_opt(u.release_date.as_ref())
                };
                vec![
                    flat(u.version.as_ref()),
                    flat(u.branch.as_ref()),
                    released,
                    flag(u.installed.as_ref(), mode.is_table()),
                    flag(u.latest.as_ref(), mode.is_table()),
                ]
            })
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No updates available.")
    }
}

#[cfg(test)]
mod tests {
    use sonarr_core::models::UpdateResource;

    fn rows(updates: &[UpdateResource], mode: crate::output::OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::UpdateView { updates }, mode)
    }

    fn item() -> UpdateResource {
        UpdateResource {
            release_date: Some("2026-01-14T04:29:53Z".parse::<jiff::Timestamp>().unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn raw_date_for_csv() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Csv)[0][2],
            "2026-01-14T04:29:53Z"
        );
    }

    #[test]
    fn humanized_date_for_table() {
        assert_eq!(
            rows(&[item()], crate::output::OutputFormat::Table)[0][2].len(),
            16
        );
    }
}

//! `sonarr languages`: list the languages Sonarr recognizes (not language profiles).

use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::languages;
use sonarr_core::SonarrClient;
use sonarr_core::models::LanguageResource;

use crate::output::{self, Outcome, OutputFormat, flat, opt};

/// Lists the languages Sonarr recognizes.
pub(crate) async fn run(client: &SonarrClient) -> crate::error::Result<Outcome<'static>> {
    let languages = languages::List::call(client, ()).await?;
    Ok(Outcome::list(move |format, out| {
        render(&languages, format, out)
    }))
}

fn render(
    languages: &[LanguageResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&LanguageView { languages }, output, None, out)
}

struct LanguageView<'a> {
    languages: &'a [LanguageResource],
}
impl output::Render for LanguageView<'_> {
    type Data = [LanguageResource];
    fn data(&self) -> &Self::Data {
        self.languages
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        self.languages
            .iter()
            .map(|l| vec![opt(l.id.as_ref()), flat(l.name.as_ref())])
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No languages.")
    }
}

#[cfg(test)]
mod tests {
    use super::render;
    use crate::output::OutputFormat;
    use sonarr_core::models::LanguageResource;

    fn rows(languages: &[LanguageResource], mode: OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::LanguageView { languages }, mode)
    }

    #[test]
    fn rows_show_id_and_name() {
        let item = LanguageResource {
            id: Some(1),
            name: Some("English".to_owned()),
            ..Default::default()
        };
        assert_eq!(
            rows(&[item], OutputFormat::Table),
            vec![vec!["1".to_owned(), "English".to_owned()]]
        );
    }

    #[test]
    fn missing_name_renders_empty() {
        let item = LanguageResource {
            id: Some(1),
            ..Default::default()
        };
        assert_eq!(rows(&[item], OutputFormat::Table)[0][1], "");
    }

    #[test]
    fn empty_table_prints_empty_state() {
        let mut out = Vec::new();
        render(
            &[],
            OutputFormat::Table,
            &mut crate::output::Out::new(&mut out, crate::output::TableWidth::Unlimited, false),
        )
        .unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "No languages.\n");
    }
}

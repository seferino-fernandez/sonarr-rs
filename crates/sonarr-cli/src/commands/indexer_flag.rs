//! `sonarr indexer-flags`: list indexer flags (bit values summed into an
//! episode file's `indexerFlags`).

use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::indexer_flags;
use sonarr_core::SonarrClient;
use sonarr_core::models::IndexerFlagResource;

use crate::output::{self, Outcome, OutputFormat, flat, opt};

/// Lists indexer flags.
pub(crate) async fn run(client: &SonarrClient) -> crate::error::Result<Outcome<'static>> {
    let flags = indexer_flags::List::call(client, ()).await?;
    Ok(Outcome::list(move |format, out| {
        render(&flags, format, out)
    }))
}

fn render(
    flags: &[IndexerFlagResource],
    output: OutputFormat,
    out: &mut output::Out<'_>,
) -> crate::error::Result<()> {
    output::emit(&IndexerFlagView { flags }, output, None, out)
}

struct IndexerFlagView<'a> {
    flags: &'a [IndexerFlagResource],
}
impl output::Render for IndexerFlagView<'_> {
    type Data = [IndexerFlagResource];
    fn data(&self) -> &Self::Data {
        self.flags
    }
    fn headers(&self, _mode: OutputFormat) -> Vec<std::borrow::Cow<'_, str>> {
        let headers = ["ID", "Name"];

        headers.iter().map(|header| (*header).into()).collect()
    }
    fn rows(&self, _mode: OutputFormat) -> Vec<Vec<String>> {
        self.flags
            .iter()
            .map(|f| vec![opt(f.id.as_ref()), flat(f.name.as_ref())])
            .collect()
    }
    fn empty_message(&self) -> Option<&str> {
        Some("No indexer flags.")
    }
}

#[cfg(test)]
mod tests {
    use super::render;
    use crate::output::OutputFormat;
    use sonarr_core::models::IndexerFlagResource;

    fn rows(flags: &[IndexerFlagResource], mode: OutputFormat) -> Vec<Vec<String>> {
        crate::output::Render::rows(&super::IndexerFlagView { flags }, mode)
    }

    #[test]
    fn rows_show_id_and_name() {
        let item = IndexerFlagResource {
            id: Some(2),
            name: Some("G_Halfleech".to_owned()),
            ..Default::default()
        };
        assert_eq!(
            rows(&[item], OutputFormat::Table),
            vec![vec!["2".to_owned(), "G_Halfleech".to_owned()]]
        );
    }

    #[test]
    fn missing_name_renders_empty() {
        let item = IndexerFlagResource {
            id: Some(2),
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
        assert_eq!(String::from_utf8(out).unwrap(), "No indexer flags.\n");
    }
}

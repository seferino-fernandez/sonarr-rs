//! The languages Sonarr recognizes.

use sonarr_core::SonarrClient;
use sonarr_core::models::LanguageResource;

use crate::{Operation, Spec};

/// Lists the languages Sonarr recognizes.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<LanguageResource>;
    const SPEC: Spec = spec! {
        cli: (
            "languages",
            "list",
            "List the languages Sonarr recognizes (ids used in custom-format, release-profile and episode-file JSON)"
        ),
        mcp: (
            "sonarr_list_languages",
            "List languages",
            "List the languages Sonarr recognizes; their ids appear in custom-format, release-profile and episode-file JSON (not language profiles)"
        ),
        policy: READ,
        view: LANGUAGES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.languages().list().await
    }
}

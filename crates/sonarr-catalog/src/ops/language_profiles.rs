//! Language profiles, which only Sonarr v3 serves.

use sonarr_core::SonarrClient;
use sonarr_core::models::{LanguageProfileId, LanguageProfileResource};

use crate::{Operation, Spec};

/// Lists every language profile.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<LanguageProfileResource>;
    const SPEC: Spec = spec! {
        cli: ("language-profiles", "list", "List all language profiles"),
        mcp: (
            "sonarr_list_language_profiles",
            "List language profiles",
            "List all language profiles (Sonarr v3)"
        ),
        policy: READ,
        view: LANGUAGE_PROFILES,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.language_profiles().list().await
    }
}

/// Shows one language profile.
pub struct Get;

impl Operation for Get {
    type Params = LanguageProfileId;
    type Output = LanguageProfileResource;
    const SPEC: Spec = spec! {
        cli: ("language-profiles", "get", "Show a single language profile by id"),
        mcp: none,
        policy: READ,
        view: LANGUAGE_PROFILES,
    };

    async fn call(
        client: &SonarrClient,
        id: LanguageProfileId,
    ) -> sonarr_core::Result<Self::Output> {
        client.language_profiles().get(id).await
    }
}

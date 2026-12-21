//! Read-only lists: language profiles, languages and indexer flags.

use super::{SonarrClient, resource_not_found};
use crate::request_spec::spec;
use crate::{Result, models};

/// Language profiles, borrowed from [`SonarrClient::language_profiles`].
///
/// Only Sonarr v3 serves them: v4 moved languages onto quality profiles.
#[derive(Clone, Copy, Debug)]
pub struct LanguageProfiles<'a> {
    client: &'a SonarrClient,
}

/// The languages Sonarr recognizes, borrowed from
/// [`SonarrClient::languages`].
#[derive(Clone, Copy, Debug)]
pub struct Languages<'a> {
    client: &'a SonarrClient,
}

/// Indexer flags, borrowed from [`SonarrClient::indexer_flags`].
#[derive(Clone, Copy, Debug)]
pub struct IndexerFlags<'a> {
    client: &'a SonarrClient,
}

impl SonarrClient {
    /// Language profiles, served only by Sonarr v3.
    #[must_use]
    pub const fn language_profiles(&self) -> LanguageProfiles<'_> {
        LanguageProfiles { client: self }
    }

    /// The languages Sonarr recognizes. These are not language profiles.
    #[must_use]
    pub const fn languages(&self) -> Languages<'_> {
        Languages { client: self }
    }

    /// Indexer flags, such as freeleech.
    #[must_use]
    pub const fn indexer_flags(&self) -> IndexerFlags<'_> {
        IndexerFlags { client: self }
    }
}

impl LanguageProfiles<'_> {
    /// `GET /api/v3/languageprofile`: every language profile.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<models::LanguageProfileResource>> {
        self.client.call(spec!(GET V3 "languageprofile")).await
    }

    /// `GET /api/v3/languageprofile/{id}`: one language profile.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(
        &self,
        id: models::LanguageProfileId,
    ) -> Result<models::LanguageProfileResource> {
        self.client
            .call(spec!(GET V3 "languageprofile" {id}))
            .await
            .map_err(|error| resource_not_found(error, "Language profile", &id))
    }
}

impl Languages<'_> {
    /// `GET /api/v3/language`: the languages Sonarr recognizes. Their ids
    /// appear in custom-format, release-profile and episode-file JSON.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<models::LanguageResource>> {
        self.client.call(spec!(GET V3 "language")).await
    }
}

impl IndexerFlags<'_> {
    /// `GET /api/v3/indexerflag`: the indexer flags. Each id is a bit value,
    /// and an episode file's `indexerFlags` is the sum of its flags' ids.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<models::IndexerFlagResource>> {
        self.client.call(spec!(GET V3 "indexerflag")).await
    }
}

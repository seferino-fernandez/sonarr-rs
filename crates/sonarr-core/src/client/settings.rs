//! The config singletons: naming, media management, indexer, download client
//! and import list settings.
//!
//! Each section is one config read from `/api/v3/config/{section}` and
//! replaced at `/api/v3/config/{section}/{id}`, where `{id}` is the body's own
//! id. [`Settings`] writes both operations once for every [`ConfigSection`];
//! pick the section with [`SonarrClient::settings`]:
//!
//! ```no_run
//! use sonarr_core::SonarrClient;
//! use sonarr_core::client::settings::MediaManagement;
//!
//! # async fn run(client: SonarrClient) -> sonarr_core::Result<()> {
//! let mut config = client.settings::<MediaManagement>().get().await?;
//! config.recycle_bin_cleanup_days = Some(14);
//! client.settings::<MediaManagement>().update(config).await?;
//! # Ok(())
//! # }
//! ```

use std::fmt;
use std::marker::PhantomData;

use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;

use self::sealed::SectionResource as _;
use super::{Query, SonarrClient};
use crate::request_spec::{RequestSpec, route, spec};
use crate::transport::ApiBase;
use crate::{Error, Result, models};

mod sealed {
    /// Seals [`super::ConfigSection`] and carries what [`super::Settings`]
    /// needs but callers do not.
    pub trait Sealed {
        /// The segment after `/api/v3/config/`, such as `naming`.
        const PATH: &'static str;
        /// The route template a read is labelled with.
        const GET_ROUTE: &'static str;
        /// The route template an update is labelled with.
        const PUT_ROUTE: &'static str;
    }

    /// A section's wire resource, which carries the id an update is sent to.
    pub trait SectionResource {
        fn config_id(&self) -> Option<i32>;
    }
}

/// A config singleton served by [`Settings`].
///
/// The trait is sealed: [`Naming`], [`MediaManagement`], [`Indexer`],
/// [`DownloadClient`] and [`ImportList`] implement it.
pub trait ConfigSection: sealed::Sealed {
    /// The section's wire resource.
    type Resource: sealed::SectionResource + Serialize + DeserializeOwned + Send + Sync;
}

macro_rules! config_section {
    ($(#[$meta:meta])* $section:ident, $path:literal, $resource:ty) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $section {}

        impl sealed::Sealed for $section {
            const PATH: &'static str = $path;
            const GET_ROUTE: &'static str = route!(GET V3 "config" $path);
            const PUT_ROUTE: &'static str = route!(PUT V3 "config" $path {id});
        }

        impl sealed::SectionResource for $resource {
            fn config_id(&self) -> Option<i32> {
                self.id
            }
        }

        impl ConfigSection for $section {
            type Resource = $resource;
        }
    };
}

config_section!(
    /// Episode, series and season folder naming.
    Naming,
    "naming",
    models::NamingConfigResource
);
config_section!(
    /// File handling: imports, permissions, the recycle bin.
    MediaManagement,
    "mediamanagement",
    models::MediaManagementConfigResource
);
config_section!(
    /// RSS sync interval and release retention.
    Indexer,
    "indexer",
    models::IndexerConfigResource
);
config_section!(
    /// Completed and failed download handling.
    DownloadClient,
    "downloadclient",
    models::DownloadClientConfigResource
);
config_section!(
    /// Import-list sync and cleanup.
    ImportList,
    "importlist",
    models::ImportListConfigResource
);

/// Read and update for config section `S`, borrowed from
/// [`SonarrClient::settings`].
pub struct Settings<'a, S> {
    client: &'a SonarrClient,
    section: PhantomData<fn() -> S>,
}

impl<S> Clone for Settings<'_, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for Settings<'_, S> {}

impl<S> fmt::Debug for Settings<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("section", &std::any::type_name::<S>())
            .field("client", self.client)
            .finish()
    }
}

impl SonarrClient {
    /// The config singleton `S`, one of the sections in
    /// [`settings`](crate::client::settings).
    #[must_use]
    pub const fn settings<S: ConfigSection>(&self) -> Settings<'_, S> {
        Settings {
            client: self,
            section: PhantomData,
        }
    }
}

impl<S: ConfigSection> Settings<'_, S> {
    /// `GET /api/v3/config/{section}`: the section's current config.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn get(&self) -> Result<S::Resource> {
        self.client
            .call(RequestSpec::new(
                S::GET_ROUTE,
                Method::GET,
                ApiBase::V3,
                vec!["config".to_owned(), S::PATH.to_owned()],
            ))
            .await
    }

    /// `PUT /api/v3/config/{section}/{id}`: replaces the section's config,
    /// returning the server's updated config. The id is read from `config`;
    /// a config read with [`get`](Self::get) always carries it.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`] without
    /// sending a request when `config` has no id.
    ///
    /// # Cancel safety
    ///
    /// Dropping the future after the request is sent does not undo it:
    /// Sonarr may still apply the change.
    pub async fn update(&self, config: S::Resource) -> Result<S::Resource> {
        let id = config.config_id().ok_or_else(|| {
            Error::invalid_input(
                "id",
                "config resource has no id; cannot target the singleton PUT",
            )
        })?;
        self.client
            .call(
                RequestSpec::new(
                    S::PUT_ROUTE,
                    Method::PUT,
                    ApiBase::V3,
                    vec!["config".to_owned(), S::PATH.to_owned(), id.to_string()],
                )
                .json(&config)?,
            )
            .await
    }
}

/// A candidate naming config to preview with [`Settings::examples`].
///
/// Each field is sent under its camelCase wire name, only when set. Sonarr
/// ignores every format field unless `id` is non-zero: with `id` absent or 0
/// it renders the saved config instead. Any field left out binds to its empty
/// default, so start from the saved [`Naming`] config and send the whole
/// candidate. The client never fills in `id`.
#[derive(Clone, Debug, Default)]
pub struct NamingExamplesQuery {
    /// Whether episodes are renamed on import (`renameEpisodes`).
    pub rename_episodes: Option<bool>,
    /// Whether illegal filename characters are replaced
    /// (`replaceIllegalCharacters`).
    pub replace_illegal_characters: Option<bool>,
    /// How colons are replaced, as Sonarr's integer code
    /// (`colonReplacementFormat`).
    pub colon_replacement_format: Option<i32>,
    /// Replacement text for colons when the custom format is selected
    /// (`customColonReplacementFormat`).
    pub custom_colon_replacement_format: Option<String>,
    /// Multi-episode naming style, as Sonarr's integer code
    /// (`multiEpisodeStyle`).
    pub multi_episode_style: Option<i32>,
    /// Format for standard episodes (`standardEpisodeFormat`).
    pub standard_episode_format: Option<String>,
    /// Format for daily episodes (`dailyEpisodeFormat`).
    pub daily_episode_format: Option<String>,
    /// Format for anime episodes (`animeEpisodeFormat`).
    pub anime_episode_format: Option<String>,
    /// Format for series folders (`seriesFolderFormat`).
    pub series_folder_format: Option<String>,
    /// Format for season folders (`seasonFolderFormat`).
    pub season_folder_format: Option<String>,
    /// Format for specials folders (`specialsFolderFormat`).
    pub specials_folder_format: Option<String>,
    /// Naming config id (`id`). Sonarr previews the other fields only when
    /// this is non-zero.
    pub id: Option<i32>,
    /// Resource name (`resourceName`).
    pub resource_name: Option<String>,
}

impl NamingExamplesQuery {
    /// The set fields as query pairs under their wire names.
    fn query(&self) -> Query {
        Query::default()
            .opt("renameEpisodes", self.rename_episodes)
            .opt("replaceIllegalCharacters", self.replace_illegal_characters)
            .opt("colonReplacementFormat", self.colon_replacement_format)
            .opt(
                "customColonReplacementFormat",
                self.custom_colon_replacement_format.as_ref(),
            )
            .opt("multiEpisodeStyle", self.multi_episode_style)
            .opt(
                "standardEpisodeFormat",
                self.standard_episode_format.as_ref(),
            )
            .opt("dailyEpisodeFormat", self.daily_episode_format.as_ref())
            .opt("animeEpisodeFormat", self.anime_episode_format.as_ref())
            .opt("seriesFolderFormat", self.series_folder_format.as_ref())
            .opt("seasonFolderFormat", self.season_folder_format.as_ref())
            .opt("specialsFolderFormat", self.specials_folder_format.as_ref())
            .opt("id", self.id)
            .opt("resourceName", self.resource_name.as_ref())
    }
}

impl Settings<'_, Naming> {
    /// `GET /api/v3/config/naming/examples`: sample filenames rendered from
    /// the saved naming config, or from a candidate passed in `query`.
    ///
    /// Only the fields set in [`NamingExamplesQuery`] are sent. Sonarr ignores
    /// every format field unless `query.id` is non-zero (it renders the saved
    /// config instead), and any field left out binds to its empty default; so
    /// start from [`get`](Self::get) and send the whole candidate. The client
    /// never fills in `id`.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn examples(
        &self,
        query: NamingExamplesQuery,
    ) -> Result<models::NamingExampleResource> {
        self.client
            .call(spec!(GET V3 "config" "naming" "examples").query(&query.query().pairs()))
            .await
    }
}

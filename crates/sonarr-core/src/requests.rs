//! Validated requests shared by Sonarr clients and front ends.

use crate::client::providers::BulkProviderKind;
use crate::{Error, Result, models};
use sealed::Sealed;
use serde::Serialize;

/// A nonempty list of ids, in the order given and with any duplicates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ids<T>(Vec<T>);

impl<T> Ids<T> {
    /// Checks that `ids` is not empty.
    ///
    /// # Errors
    /// Returns [`Error::InvalidInput`] naming `field` for an empty list.
    pub fn new(field: &str, ids: Vec<T>) -> Result<Self> {
        if ids.is_empty() {
            return Err(Error::invalid_input(
                field.to_owned(),
                format!("{field} must contain at least one id"),
            ));
        }
        Ok(Self(ids))
    }
    /// Borrows the ids.
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
    /// Returns the ids.
    pub fn into_vec(self) -> Vec<T> {
        self.0
    }
}

/// Optional pagination and sorting. Each unset field is left out of the
/// request, so Sonarr's own default applies.
///
/// ```
/// use sonarr_core::requests::Paging;
/// use sonarr_core::models::SortDirection;
///
/// let paging = Paging {
///     page: Some(2),
///     page_size: Some(50),
///     sort_direction: Some(SortDirection::Descending),
///     ..Paging::default()
/// };
/// assert_eq!(paging.sort_key, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paging {
    /// The 1-based page number.
    pub page: Option<u32>,
    /// Records per page.
    pub page_size: Option<u32>,
    /// The endpoint's sort key, such as `date`.
    pub sort_key: Option<String>,
    /// The sort direction.
    pub sort_direction: Option<models::SortDirection>,
}
impl Paging {
    /// The query pairs, refusing a page or page size of zero.
    pub(crate) fn query(&self) -> Result<crate::client::Query> {
        for (field, value) in [("page", self.page), ("page_size", self.page_size)] {
            if value == Some(0) {
                return Err(Error::invalid_input(
                    field,
                    format!("{field} must be at least 1"),
                ));
            }
        }
        Ok(crate::client::Query::default()
            .opt("page", self.page)
            .opt("pageSize", self.page_size)
            .opt("sortKey", self.sort_key.as_ref())
            .opt("sortDirection", self.sort_direction.as_ref()))
    }
}

/// Tag ids paired with their application mode.
#[derive(Debug, Clone)]
pub struct TagEdit {
    tags: Ids<models::TagId>,
    apply_tags: models::ApplyTags,
}
impl TagEdit {
    /// Builds a tag edit, or no edit when both arguments are absent.
    ///
    /// # Errors
    /// Returns [`Error::InvalidInput`] for unpaired arguments or an empty tag list.
    pub fn new(
        tags: Option<Vec<models::TagId>>,
        apply_tags: Option<models::ApplyTags>,
    ) -> Result<Option<Self>> {
        match (tags, apply_tags) {
            (None, None) => Ok(None),
            (Some(tags), Some(apply_tags)) => Ok(Some(Self {
                tags: Ids::new("tags", tags)?,
                apply_tags,
            })),
            _ => Err(Error::invalid_input(
                "tags, apply_tags",
                "tags and apply_tags must be supplied together",
            )),
        }
    }
}

/// A lookup result configured for addition to the library.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct SeriesAdd(models::SeriesResource);
impl SeriesAdd {
    /// Sets the four addition options on an otherwise unchanged lookup result.
    #[must_use]
    pub fn from_lookup(
        mut lookup: models::SeriesResource,
        quality_profile_id: models::QualityProfileId,
        root_folder_path: String,
        language_profile_id: Option<models::LanguageProfileId>,
        monitored: bool,
    ) -> Self {
        lookup.quality_profile_id = Some(quality_profile_id.into());
        lookup.language_profile_id = language_profile_id.map(Into::into);
        lookup.root_folder_path = Some(root_folder_path);
        lookup.monitored = Some(monitored);
        Self(lookup)
    }
}

/// Editable series settings; omitted options leave existing values unchanged.
#[derive(Debug, Clone, Default)]
pub struct SeriesEdits {
    /// Whether the series are monitored.
    pub monitored: Option<bool>,
    /// Monitoring policy for newly added items.
    pub monitor_new_items: Option<models::NewItemMonitorTypes>,
    /// Quality profile id.
    pub quality_profile_id: Option<models::QualityProfileId>,
    /// Series type.
    pub series_type: Option<models::SeriesTypes>,
    /// Whether seasons have separate folders.
    pub season_folder: Option<bool>,
    /// Root folder path.
    pub root_folder_path: Option<String>,
    /// Move existing files when true; otherwise omit the flag.
    pub move_files: bool,
}

/// A validated series editor request.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct SeriesBulkEdit {
    resource: models::SeriesEditorResource,
    #[serde(skip)]
    ids: Ids<models::SeriesId>,
}
impl SeriesBulkEdit {
    /// Builds a series edit with at least one change.
    ///
    /// # Errors
    /// Returns [`Error::InvalidInput`] when there are no edits.
    pub fn new(
        ids: Ids<models::SeriesId>,
        tags: Option<TagEdit>,
        edits: SeriesEdits,
    ) -> Result<Self> {
        if edits.monitored.is_none()
            && edits.monitor_new_items.is_none()
            && edits.quality_profile_id.is_none()
            && edits.series_type.is_none()
            && edits.season_folder.is_none()
            && edits.root_folder_path.is_none()
            && !edits.move_files
            && tags.is_none()
        {
            return Err(Error::invalid_input(
                "edits",
                "at least one edit option must be supplied",
            ));
        }
        let mut resource = models::SeriesEditorResource {
            series_ids: Some(ids.as_slice().to_vec()),
            monitored: edits.monitored,
            monitor_new_items: edits.monitor_new_items,
            quality_profile_id: edits.quality_profile_id,
            series_type: edits.series_type,
            season_folder: edits.season_folder,
            root_folder_path: edits.root_folder_path,
            move_files: edits.move_files.then_some(true),
            ..Default::default()
        };
        if let Some(tags) = tags {
            resource.tags = Some(tags.tags.into_vec());
            resource.apply_tags = Some(tags.apply_tags);
        }
        Ok(Self { resource, ids })
    }
    /// The affected series ids.
    pub fn ids(&self) -> &[models::SeriesId] {
        self.ids.as_slice()
    }
}

/// A series deletion. Flags left at `No` are omitted from the body.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct SeriesBulkDelete {
    resource: models::SeriesEditorResource,
    #[serde(skip)]
    ids: Ids<models::SeriesId>,
}
impl SeriesBulkDelete {
    /// Builds a deletion of `ids`.
    #[must_use]
    pub fn new(
        ids: Ids<models::SeriesId>,
        delete_files: models::DeleteFiles,
        add_import_list_exclusion: models::AddImportListExclusion,
    ) -> Self {
        let resource = models::SeriesEditorResource {
            series_ids: Some(ids.as_slice().to_vec()),
            delete_files: delete_files.is_yes().then_some(true),
            add_import_list_exclusion: add_import_list_exclusion.is_yes().then_some(true),
            ..Default::default()
        };
        Self { resource, ids }
    }
    /// The affected series ids.
    pub fn ids(&self) -> &[models::SeriesId] {
        self.ids.as_slice()
    }
}

/// A validated season-pass document, preserved unchanged.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct SeasonPass {
    resource: models::SeasonPassResource,
    #[serde(skip)]
    ids: Vec<models::SeriesId>,
}
impl SeasonPass {
    /// Checks the series ids and monitoring-options dependency.
    ///
    /// # Errors
    /// Returns [`Error::InvalidInput`] for missing series, a series without an
    /// id, or ignore flags without a monitor mode.
    pub fn new(pass: models::SeasonPassResource) -> Result<Self> {
        let series = pass
            .series
            .as_ref()
            .filter(|series| !series.is_empty())
            .ok_or_else(|| {
                Error::invalid_input("series", "season pass must list at least one series")
            })?;
        let ids = series
            .iter()
            .map(|series| {
                series.id.ok_or_else(|| {
                    Error::invalid_input(
                        "series",
                        "every season pass series must have a positive id",
                    )
                })
            })
            .collect::<Result<Vec<_>>>()?;
        if let Some(options) = &pass.monitoring_options
            && options.monitor.is_none()
            && (options.ignore_episodes_with_files.is_some()
                || options.ignore_episodes_without_files.is_some())
        {
            return Err(Error::invalid_input(
                "ignore_episodes_with_files, ignore_episodes_without_files",
                "ignore_episodes_with_files and ignore_episodes_without_files require monitor",
            ));
        }
        Ok(Self {
            resource: pass,
            ids,
        })
    }
    /// The series ids in document order.
    pub fn series_ids(&self) -> &[models::SeriesId] {
        &self.ids
    }
}

/// A command to queue with
/// [`Commands::run`](crate::client::Commands::run): Sonarr's command name
/// and any per-command fields.
///
/// Sonarr resolves the name case-insensitively against its command classes
/// and reads the whole request body into the matched command, so the fields
/// are sent at the top level next to `"name"`. There is no client-side
/// allowlist: an unknown name or bad field is rejected by Sonarr.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct CommandRequest(serde_json::Map<String, serde_json::Value>);

impl CommandRequest {
    /// The command `name` with `fields`; with `None` the body is exactly
    /// `{"name": "<name>"}`.
    ///
    /// # Examples
    ///
    /// ```
    /// use serde_json::json;
    /// use sonarr_core::requests::CommandRequest;
    ///
    /// let fields = json!({"seriesId": 7});
    /// let request = CommandRequest::new("RefreshSeries", fields.as_object().cloned())?;
    /// assert_eq!(request.name(), "RefreshSeries");
    /// assert_eq!(
    ///     serde_json::to_value(&request)?,
    ///     json!({"name": "RefreshSeries", "seriesId": 7})
    /// );
    ///
    /// let conflicting = json!({"name": "RescanSeries"});
    /// assert!(CommandRequest::new("RefreshSeries", conflicting.as_object().cloned()).is_err());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when `fields` carries a `name` that
    /// differs from `name`.
    pub fn new(
        name: &str,
        fields: Option<serde_json::Map<String, serde_json::Value>>,
    ) -> Result<Self> {
        let mut fields = fields.unwrap_or_default();
        if let Some(existing) = fields.get("name")
            && existing.as_str() != Some(name)
        {
            return Err(Error::invalid_input(
                "body.name",
                format!("command body name {existing} conflicts with command name \"{name}\""),
            ));
        }
        fields.insert(
            "name".to_owned(),
            serde_json::Value::String(name.to_owned()),
        );
        Ok(Self(fields))
    }

    /// The command's name.
    pub fn name(&self) -> &str {
        self.0
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
    }
}

mod sealed {
    use super::{Result, Serialize, TagEdit};
    pub trait Sealed: Serialize + Clone + std::fmt::Debug + Default {
        /// The id type of the providers the resource targets.
        type Target;
        fn validate(&self, has_tags: bool) -> Result<()>;
        fn set_targets(&mut self, ids: Vec<Self::Target>, tags: Option<TagEdit>);
    }
}
/// The three supported provider bulk-resource types. This trait is sealed.
pub trait ProviderFields: Sealed<Target = <Self as ProviderFields>::Id> {
    /// The id type of the providers the resource targets.
    type Id;
}

/// A validated bulk edit for an indexer, download client, or import list.
#[derive(Serialize)]
#[serde(transparent, bound(serialize = ""))]
pub struct ProviderBulkEdit<K: BulkProviderKind> {
    resource: K::BulkEdit,
    #[serde(skip)]
    ids: Ids<K::Id>,
}
impl<K: BulkProviderKind> ProviderBulkEdit<K> {
    /// Combines validated targets and tags with kind-specific edits.
    ///
    /// # Errors
    /// Returns [`Error::InvalidInput`] for targets already present on `fields`
    /// or no edits.
    pub fn new(ids: Ids<K::Id>, tags: Option<TagEdit>, mut fields: K::BulkEdit) -> Result<Self> {
        fields.validate(tags.is_some())?;
        fields.set_targets(ids.as_slice().to_vec(), tags);
        Ok(Self {
            resource: fields,
            ids,
        })
    }
    /// The affected provider ids.
    pub fn ids(&self) -> &[K::Id] {
        self.ids.as_slice()
    }
}

impl<K: BulkProviderKind> Clone for ProviderBulkEdit<K> {
    fn clone(&self) -> Self {
        Self {
            resource: self.resource.clone(),
            ids: self.ids.clone(),
        }
    }
}

impl<K: BulkProviderKind> std::fmt::Debug for ProviderBulkEdit<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderBulkEdit")
            .field("resource", &self.resource)
            .field("ids", &self.ids)
            .finish()
    }
}

/// Builds an ids-only bulk-delete body using the sealed target setter.
pub(crate) fn provider_delete_body<R: ProviderFields>(ids: Vec<R::Id>) -> R {
    let mut resource = R::default();
    resource.set_targets(ids, None);
    resource
}

macro_rules! provider_fields {
    ($ty:ty, $id:ty, [$($field:ident),+]) => {
        impl ProviderFields for $ty {
            type Id = $id;
        }
        impl sealed::Sealed for $ty {
            type Target = $id;
            fn validate(&self, has_tags: bool) -> Result<()> {
                if self.ids.is_some() || self.tags.is_some() || self.apply_tags.is_some() {
                    return Err(Error::invalid_input("ids, tags, apply_tags", "set ids, tags and apply_tags through ProviderBulkEdit::new, not on the resource"));
                }
                if !has_tags && $(self.$field.is_none())&&+ {
                    return Err(Error::invalid_input("edits", "at least one edit option must be supplied"));
                }
                Ok(())
            }
            fn set_targets(&mut self, ids: Vec<$id>, tags: Option<TagEdit>) {
                self.ids = Some(ids);
                if let Some(tags) = tags {
                    self.tags = Some(tags.tags.into_vec());
                    self.apply_tags = Some(tags.apply_tags);
                }
            }
        }
    };
}
provider_fields!(
    models::IndexerBulkResource,
    models::IndexerId,
    [
        enable_rss,
        enable_automatic_search,
        enable_interactive_search,
        priority
    ]
);
provider_fields!(
    models::DownloadClientBulkResource,
    models::DownloadClientId,
    [
        enable,
        priority,
        remove_completed_downloads,
        remove_failed_downloads
    ]
);
provider_fields!(
    models::ImportListBulkResource,
    models::ImportListId,
    [enable_automatic_add, root_folder_path, quality_profile_id]
);

/// Maps selected manual-import items to commit files in input order.
///
/// # Errors
/// Returns [`Error::InvalidInput`] with the item index if an item cannot be mapped.
pub fn manual_import_files(items: Vec<serde_json::Value>) -> Result<Vec<models::ManualImportFile>> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            models::ManualImportFile::from_item(item).map_err(|error| {
                Error::invalid_input(
                    format!("items[{index}]"),
                    format!(
                        "invalid manual-import item {index}: {}",
                        crate::error::DeserializationError::from(error)
                    ),
                )
            })
        })
        .collect()
}

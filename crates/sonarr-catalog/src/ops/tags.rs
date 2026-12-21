//! Tags, and the resources that reference each.

use sonarr_core::SonarrClient;
use sonarr_core::models::{TagDetailsResource, TagId, TagResource};

use crate::{Operation, Spec};

/// Lists every tag.
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<TagResource>;
    const SPEC: Spec = spec! {
        cli: ("tags", "list", "List all tags"),
        mcp: (
            "sonarr_list_tags",
            "List tags",
            "List all tags"
        ),
        policy: READ,
        view: TAGS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.tags().list().await
    }
}

/// Shows one tag.
pub struct Get;

impl Operation for Get {
    type Params = TagId;
    type Output = TagResource;
    const SPEC: Spec = spec! {
        cli: ("tags", "get", "Show a single tag by id"),
        mcp: (
            "sonarr_get_tag",
            "Get tag",
            "Get one tag as {id, label}. To see what uses the tag (series, profiles and so on), call sonarr_get_tag_details instead"
        ),
        policy: READ,
        view: TAGS,
    };

    async fn call(client: &SonarrClient, id: TagId) -> sonarr_core::Result<Self::Output> {
        client.tags().get(id).await
    }
}

/// Creates a tag.
pub struct Create;

impl Operation for Create {
    type Params = TagResource;
    type Output = TagResource;
    const SPEC: Spec = spec! {
        cli: ("tags", "create", "Create a tag"),
        mcp: (
            "sonarr_add_tag",
            "Add tag",
            "Create a tag with the given label"
        ),
        policy: CLOSED_CREATE,
        view: TAGS,
    };

    async fn call(
        client: &SonarrClient,
        resource: TagResource,
    ) -> sonarr_core::Result<Self::Output> {
        client.tags().create(resource).await
    }
}

/// Deletes a tag.
pub struct Delete;

impl Operation for Delete {
    type Params = TagId;
    type Output = ();
    const SPEC: Spec = spec! {
        cli: ("tags", "delete", "Delete a tag"),
        mcp: (
            "sonarr_delete_tag",
            "Delete tag",
            "Delete a tag by id"
        ),
        policy: DELETE,
        view: RECEIPT,
    };

    async fn call(client: &SonarrClient, id: TagId) -> sonarr_core::Result<Self::Output> {
        client.tags().delete(id).await
    }
}

/// Lists every tag with the resources that reference it.
pub struct Details;

impl Operation for Details {
    type Params = ();
    type Output = Vec<TagDetailsResource>;
    const SPEC: Spec = spec! {
        cli: ("tags", "details", "List tags with every attached entity category"),
        mcp: (
            "sonarr_list_tag_details",
            "List tag details",
            "List tags with the ids of every resource that references them"
        ),
        policy: READ,
        view: TAG_DETAILS,
    };

    async fn call(client: &SonarrClient, (): ()) -> sonarr_core::Result<Self::Output> {
        client.tags().details().await
    }
}

/// Shows one tag with the resources that reference it.
pub struct Detail;

impl Operation for Detail {
    type Params = TagId;
    type Output = TagDetailsResource;
    const SPEC: Spec = spec! {
        cli: ("tags", "detail", "Show every entity attached to one tag"),
        mcp: (
            "sonarr_get_tag_details",
            "Get tag details",
            "Get one tag and the ids of every resource that references it"
        ),
        policy: READ,
        view: TAG_DETAILS,
    };

    async fn call(client: &SonarrClient, id: TagId) -> sonarr_core::Result<Self::Output> {
        client.tags().detail(id).await
    }
}

/// Renames a tag.
pub struct Update;

impl Operation for Update {
    type Params = TagResource;
    type Output = TagResource;
    const SPEC: Spec = spec! {
        cli: ("tags", "update", "Rename a tag"),
        mcp: (
            "sonarr_update_tag",
            "Update tag",
            "Update a tag's label"
        ),
        policy: CLOSED_UPDATE,
        view: TAGS,
    };

    async fn call(client: &SonarrClient, tag: TagResource) -> sonarr_core::Result<Self::Output> {
        client.tags().update(tag).await
    }
}

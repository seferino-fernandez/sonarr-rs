//! The handle for one provider kind's operations.

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::marker::PhantomData;

use super::test_results::{fill_names, provider_test, provider_test_all};
use super::{
    BulkProviderKind, ProviderKind, ProviderResource, ProviderTestAllResult, ProviderTestResult,
};
use crate::client::{Query, SonarrClient, reject_masked_fields, require_id, resource_not_found};
use crate::redact::{
    provider_has_masked_field, refuse_case_variant_provider_keys,
    refuse_exact_provider_keys_in_extra, refuse_masked_provider_secret_with_changed_settings,
    refuse_unrestorable_masked_fields,
};
use crate::request_spec::spec;
use crate::requests::{self, ProviderBulkEdit};
use crate::{Error, Result, models};

/// A borrowed client for one provider kind. Reads preserve secret values.
pub struct Providers<'a, K: ProviderKind> {
    client: &'a SonarrClient,
    kind: PhantomData<fn() -> K>,
}
impl<K: ProviderKind> Clone for Providers<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K: ProviderKind> Copy for Providers<'_, K> {}
impl<K: ProviderKind> Debug for Providers<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Providers")
            .field("client", &self.client)
            .field("kind", &K::PATH)
            .finish()
    }
}
impl SonarrClient {
    /// Operations on the providers of kind `K`, one of the kinds in
    /// [`providers`](crate::client::providers).
    #[must_use]
    pub const fn providers<K: ProviderKind>(&self) -> Providers<'_, K> {
        Providers {
            client: self,
            kind: PhantomData,
        }
    }
}
impl<K: ProviderKind> Providers<'_, K> {
    /// Lists all configured providers. Secrets are returned raw; present them
    /// through [`Redacted`](crate::redact::Redacted).
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn list(&self) -> Result<Vec<K::Resource>> {
        self.client.call(spec!(GET V3 {kind = K::PATH})).await
    }

    /// Gets a single provider by id.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn get(&self, id: K::Id) -> Result<K::Resource> {
        self.client
            .call(spec!(GET V3 {kind = K::PATH} {id}))
            .await
            .map_err(|error| resource_not_found(error, K::TITLE, &id))
    }

    /// Lists provider implementation templates (one per available implementation).
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn schema(&self) -> Result<Vec<K::Resource>> {
        self.client
            .call(spec!(GET V3 {kind = K::PATH} "schema"))
            .await
    }

    /// Deletes a provider by id.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn delete(&self, id: K::Id) -> Result<()> {
        self.client
            .send(spec!(DELETE V3 {kind = K::PATH} {id}))
            .await
            .map(drop)
            .map_err(|error| resource_not_found(error, K::TITLE, &id))
    }

    /// `POST /api/v3/{kind}`: create a provider; returns the created
    /// resource with its server-assigned id. Any `provider.id` is cleared so no
    /// id is sent. With [`ForceSave::Yes`](models::ForceSave::Yes),
    /// `forceSave=true` is sent so Sonarr saves even when its connection test
    /// fails; otherwise the parameter is omitted.
    ///
    /// A field whose value is [`REDACTION_MASK`](crate::redact::REDACTION_MASK) is
    /// rejected: a create has no stored secret for Sonarr to restore, so the
    /// real secret must be copied in first.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`]
    /// without sending a request when
    /// any field value is the redaction mask; the message names each such
    /// field.
    /// Sonarr's HTTP 400 validation-failure array is returned as the raw body.
    pub async fn create(
        &self,
        mut resource: K::Resource,
        force_save: models::ForceSave,
    ) -> Result<K::Resource> {
        reject_masked_fields(K::NOUN, Some(resource.fields()))?;
        resource.set_id(None);
        let query = Query::default().opt("forceSave", force_save.is_yes().then_some(true));
        self.client
            .call(
                spec!(POST V3 {kind = K::PATH})
                    .query(&query.pairs())
                    .json(&resource)?,
            )
            .await
    }

    /// `PUT /api/v3/{kind}/{id}`: replace a provider; returns the
    /// server's updated resource. The id is read from `provider.id`; an absent id
    /// is rejected before any request. With
    /// [`ForceSave::Yes`](models::ForceSave::Yes), `forceSave=true` is sent;
    /// otherwise the parameter is omitted.
    ///
    /// Field values are sent as given. A secret field holding
    /// [`REDACTION_MASK`](crate::redact::REDACTION_MASK) is sent as the mask, and
    /// Sonarr keeps the stored secret for it, so a fetched and redacted
    /// provider can be edited and resubmitted.
    ///
    /// When a field holds the mask, the stored provider is fetched first. A
    /// masked field the stored provider marks `password` or `apiKey` keeps its
    /// secret, and the update is then refused unless `implementation`,
    /// `configContract` and every other `fields[]` value match the stored
    /// ones, so a stored secret is never sent to a changed destination.
    /// Top-level settings such as `name`, `enable`, `priority` and `tags` may
    /// change alongside a masked secret.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors). Returns [`Error::InvalidInput`] when the resource has no required `id`.
    /// Returns [`Error::InvalidInput`] without sending a request when the body spells `id`, `fields`,
    /// `implementation`, `configContract` or a field's `name`, `value` or
    /// `privacy` in another letter case, which Sonarr would bind unchecked; or
    /// when the resource's `extra` map holds `id`, `fields`, `implementation`
    /// or `configContract`, or a field's `extra` holds `name`, `value` or
    /// `privacy`, spelled exactly, which would send a second copy of that typed
    /// field. Those messages name each such key, an `extra` key with its
    /// location such as `extra.id` or `fields[0].extra.value`, but no values.
    /// Returns [`Error::InvalidInput`] without sending the update when
    /// a masked secret is kept while another setting changed (after the GET of the
    /// stored provider); that message names the secret fields and changed keys
    /// but no values. Returns [`Error::InvalidInput`] without sending the
    /// update when the mask is sent for a stored field that output presents
    /// masked but Sonarr does not restore, such as a `userName` field; that
    /// message names those fields. Returns
    /// [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    /// Sonarr's HTTP 400 validation-failure array is returned as the raw body.
    pub async fn update(
        &self,
        resource: K::Resource,
        force_save: models::ForceSave,
    ) -> Result<K::Resource> {
        let id = require_id(resource.id(), K::NOUN)?;
        refuse_masked_provider_secret_update(&resource, || self.get(id)).await?;
        let query = Query::default().opt("forceSave", force_save.is_yes().then_some(true));
        self.client
            .call(
                spec!(PUT V3 {kind = K::PATH} {id})
                    .query(&query.pairs())
                    .json(&resource)?,
            )
            .await
            .map_err(|error| resource_not_found(error, K::TITLE, &id))
    }

    /// Tests an existing provider's configuration by id.
    ///
    /// Fetches the provider and POSTs it, unknown fields included, to
    /// `/api/v3/{kind}/test`. A provider that fails validation returns
    /// `is_valid: false` with its validation failures, rather than an error.
    /// With [`ForceTest::Yes`](models::ForceTest::Yes), `forceTest=true` is
    /// sent so Sonarr ignores validation warnings; otherwise the
    /// parameter is omitted.
    ///
    /// # Errors
    ///
    /// Returns [`Error::RateLimited`] when Sonarr responds with HTTP 429 and
    /// [`Error::Api`] for another non-success response. Returns [`Error::Http`]
    /// when the request cannot be sent or its response body cannot be read, and
    /// [`Error::Deserialization`] when a successful response body cannot be decoded.
    /// Returns [`Error::NotFound`](crate::Error::NotFound) for an unknown id.
    pub async fn test(
        &self,
        id: K::Id,
        force_test: models::ForceTest,
    ) -> Result<ProviderTestResult> {
        let resource = self.get(id).await?;
        let body = serde_json::to_value(&resource).map_err(|error| Error::Deserialization {
            endpoint: "POST /api/v3/{kind}/test",
            source: error.into(),
        })?;
        provider_test(self.client, K::PATH, body, force_test)
            .await
            .map_err(|error| resource_not_found(error, K::TITLE, &id))
    }

    /// Tests every configured provider. The server's `testall` response omits
    /// provider names, so blank names are backfilled from the provider list.
    ///
    /// # Errors
    ///
    /// Returns [`Error::RateLimited`] when Sonarr responds with HTTP 429 and
    /// [`Error::Api`] for another non-success response. An HTTP 400 whose body
    /// is the per-provider results array (Sonarr's answer when any provider
    /// fails) is not an error: it returns `Ok` with those results. Returns
    /// [`Error::Http`] when a request cannot be sent or its response body cannot
    /// be read, and [`Error::Deserialization`] when a successful response body
    /// cannot be decoded. Errors from the provider-list request used to backfill
    /// names are returned as-is.
    pub async fn test_all(&self) -> Result<Vec<ProviderTestAllResult<K::Id>>> {
        let mut results = provider_test_all::<K::Id>(self.client, K::PATH).await?;
        if results.iter().any(|r| r.name.is_empty()) {
            let names: HashMap<K::Id, String> = self
                .list()
                .await?
                .into_iter()
                .filter_map(|i| Some((i.id()?, i.name()?.to_owned())))
                .collect();
            fill_names(&mut results, &names);
        }
        Ok(results)
    }
}

impl<K: BulkProviderKind> Providers<'_, K> {
    /// `PUT /api/v3/{kind}/bulk`: apply the same edits to many providers;
    /// returns the updated providers. The body is sent as given: `ids` selects
    /// the providers, and `tags` with `apply_tags` and the other set fields are
    /// applied to each.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn bulk_edit(&self, edit: ProviderBulkEdit<K>) -> Result<Vec<K::Resource>> {
        self.client
            .call(spec!(PUT V3 {kind = K::PATH} "bulk").json(&edit)?)
            .await
    }

    /// `DELETE /api/v3/{kind}/bulk`: delete many providers by id.
    ///
    /// # Errors
    ///
    /// See [errors](crate#errors).
    pub async fn bulk_delete(&self, ids: Vec<K::Id>) -> Result<()> {
        let resource = requests::provider_delete_body::<K::BulkEdit>(ids);
        self.client
            .send(spec!(DELETE V3 {kind = K::PATH} "bulk").json(&resource)?)
            .await
            .map(drop)
    }
}

/// Checks exact extra collisions, then case variants, before fetching only for a mask.
async fn refuse_masked_provider_secret_update<R, F>(
    outgoing: &R,
    stored: impl FnOnce() -> F,
) -> Result<()>
where
    R: ProviderResource,
    F: Future<Output = Result<R>>,
{
    refuse_exact_provider_keys_in_extra(outgoing.extra(), outgoing.fields())?;
    refuse_case_variant_provider_keys(outgoing)?;
    if !provider_has_masked_field(outgoing) {
        return Ok(());
    }
    let stored = stored().await?;
    refuse_unrestorable_masked_fields(outgoing, &stored)?;
    refuse_masked_provider_secret_with_changed_settings(outgoing, &stored)
}

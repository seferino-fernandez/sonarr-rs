//! Operations that queue a Sonarr command and return before it runs.

use sonarr_catalog::Operation;
use sonarr_core::SonarrClient;
use sonarr_core::models::CommandResource;

use crate::error::Result;
use crate::output::Outcome;
use crate::output::receipt::Receipt;

/// Runs `O`, an operation the catalogue marks `queued`, and reports the
/// command Sonarr queued for it.
pub(crate) async fn queue<O: Operation<Output = CommandResource>>(
    client: &SonarrClient,
    params: O::Params,
) -> Result<Outcome<'static>> {
    let command = O::call(client, params).await?;
    let operation = operation_name::<O>();
    Ok(Outcome::Receipt(Receipt::queued(operation, command.id)))
}

/// The subcommand as typed: the last word of the operation's CLI path.
fn operation_name<O: Operation>() -> &'static str {
    O::SPEC
        .adapters
        .cli
        .and_then(|face| face.name.rsplit(' ').next())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use sonarr_catalog::ops::{commands, manual_import};

    use super::operation_name;

    #[test]
    fn the_operation_is_the_last_word_of_the_command_path() {
        assert_eq!(operation_name::<commands::RssSync>(), "rss-sync");
        assert_eq!(operation_name::<manual_import::Commit>(), "commit");
    }
}

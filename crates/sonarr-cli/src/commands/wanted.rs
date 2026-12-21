//! `sonarr wanted`: missing and cutoff-unmet episodes.

use clap::Subcommand;
use sonarr_catalog::Operation as _;
use sonarr_catalog::ops::{Page, wanted};
use sonarr_core::SonarrClient;
use sonarr_core::client::WantedCutoffQuery;
use sonarr_core::client::WantedMissingQuery;
use sonarr_core::models::EpisodeResourcePagingResource;

use crate::commands::calendar::CalendarView;
use crate::output::{self, Outcome, OutputFormat};
use crate::utils::filters::switch;
use crate::utils::paging::{PageArgs, PageMeta};

/// `wanted` subcommands.
#[derive(Subcommand)]
pub(crate) enum WantedCommand {
    /// Monitored episodes with no file.
    Missing {
        #[command(flatten)]
        paging: PageArgs,
        /// Filter by monitored status.
        #[arg(long)]
        monitored: Option<bool>,
        /// Embed each episode's series (`false` to leave it out).
        #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
        include_series: bool,
        /// Include episode images.
        #[arg(long)]
        include_images: bool,
    },
    /// Episodes whose file is below the quality cutoff.
    Cutoff {
        #[command(flatten)]
        paging: PageArgs,
        /// Filter by monitored status.
        #[arg(long)]
        monitored: Option<bool>,
        /// Embed each episode's series (`false` to leave it out).
        #[arg(long, action = clap::ArgAction::Set, default_value_t = true)]
        include_series: bool,
        /// Embed each episode's file.
        #[arg(long)]
        include_episode_file: bool,
        /// Include episode images.
        #[arg(long)]
        include_images: bool,
    },
}

/// Runs a `wanted` subcommand.
pub(crate) async fn run(
    command: &WantedCommand,
    client: &SonarrClient,
) -> crate::error::Result<Outcome<'static>> {
    match command {
        WantedCommand::Missing {
            paging: page_args @ PageArgs {
                page, page_size, ..
            },
            monitored,
            include_series,
            include_images,
        } => {
            let query = WantedMissingQuery {
                monitored: *monitored,
                include_series: Some(*include_series),
                include_images: switch(*include_images),
            };
            let result = wanted::Missing::call(
                client,
                Page {
                    paging: page_args.to_request(),
                    query,
                },
            )
            .await?;
            Ok(paged(result, *page, *page_size, "No missing episodes."))
        }
        WantedCommand::Cutoff {
            paging: page_args @ PageArgs {
                page, page_size, ..
            },
            monitored,
            include_series,
            include_episode_file,
            include_images,
        } => {
            let query = WantedCutoffQuery {
                monitored: *monitored,
                include_series: Some(*include_series),
                include_episode_file: switch(*include_episode_file),
                include_images: switch(*include_images),
            };
            let result = wanted::Cutoff::call(
                client,
                Page {
                    paging: page_args.to_request(),
                    query,
                },
            )
            .await?;
            Ok(paged(
                result,
                *page,
                *page_size,
                "No cutoff-unmet episodes.",
            ))
        }
    }
}

/// One page of wanted episodes, with the paging footer table mode prints.
fn paged(
    result: EpisodeResourcePagingResource,
    page: u32,
    page_size: u32,
    empty_msg: &'static str,
) -> Outcome<'static> {
    let shown = result.records.as_ref().map_or(0, Vec::len);
    let meta = PageMeta::new(page, page_size, result.total_records, shown);
    Outcome::paged(meta, move |format, footer, out| {
        render(&result, format, out, empty_msg, footer)
    })
}

fn render(
    paging: &EpisodeResourcePagingResource,
    output: OutputFormat,
    out: &mut output::Out<'_>,
    empty_msg: &str,
    page: Option<PageMeta>,
) -> crate::error::Result<()> {
    let episodes = paging.records.as_ref().map_or(&[][..], Vec::as_slice);
    output::emit(
        &output::Paged::new(
            &CalendarView {
                episodes,
                empty_msg,
            },
            paging.page,
            paging.page_size,
            paging.total_records,
        ),
        output,
        page,
        out,
    )
}

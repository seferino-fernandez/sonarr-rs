//! `--page` and `--page-size`, shared by every paged list.

use sonarr_core::models::SortDirection;
use sonarr_core::requests::Paging;

/// Most records one page asks for.
const MAX_PAGE_SIZE: i64 = 1000;

/// Shared paging flags for commands with endpoint-defined sorting.
#[derive(clap::Args)]
pub(crate) struct PageArgs {
    /// 1-based page number.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    pub page: u32,
    /// Records per page, from 1 through 1000.
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=MAX_PAGE_SIZE))]
    pub page_size: u32,
    /// Sort key (endpoint default when omitted).
    #[arg(long)]
    pub sort_key: Option<String>,
    /// Sort direction.
    #[arg(long, value_enum)]
    pub sort_direction: Option<SortDirection>,
}

impl PageArgs {
    /// The paging the CLI flags ask for.
    pub(crate) fn to_request(&self) -> Paging {
        Paging {
            page: Some(self.page),
            page_size: Some(self.page_size),
            sort_key: self.sort_key.clone(),
            sort_direction: self.sort_direction.clone(),
        }
    }
}

/// Paging metadata pulled off a `*PagingResource` envelope, for the
/// table-mode footer (see [`crate::output::paging_footer`]).
#[derive(Clone, Copy)]
pub(crate) struct PageMeta {
    /// 1-based page number requested.
    pub page: u32,
    /// Records per page requested.
    pub page_size: u32,
    /// Total records across all pages.
    pub total: i32,
}

impl PageMeta {
    /// Builds from raw envelope fields. `total` falls back to `shown` (the
    /// record count on this page) when the server omits `total_records`.
    pub(crate) fn new(page: u32, page_size: u32, total: Option<i32>, shown: usize) -> Self {
        let total = total.unwrap_or_else(|| i32::try_from(shown).unwrap_or(i32::MAX));
        PageMeta {
            page,
            page_size,
            total,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::{Args as _, FromArgMatches as _};

    use super::PageArgs;

    fn parse(argv: &[&str]) -> Result<PageArgs, clap::Error> {
        let command = PageArgs::augment_args(clap::Command::new("t"));
        let matches = command.try_get_matches_from(argv)?;
        PageArgs::from_arg_matches(&matches)
    }

    #[test]
    fn the_first_page_of_fifty_by_default() {
        let paging = parse(&["t"]).unwrap();
        assert_eq!((paging.page, paging.page_size), (1, 50));
    }

    #[test]
    fn a_page_is_one_or_more() {
        assert_eq!(parse(&["t", "--page", "1"]).unwrap().page, 1);
        assert_eq!(
            parse(&["t", "--page", &u32::MAX.to_string()]).unwrap().page,
            u32::MAX
        );
        for page in ["0", "-1"] {
            assert!(parse(&["t", "--page", page]).is_err(), "{page}");
        }
    }

    #[test]
    fn a_page_holds_one_to_a_thousand_records() {
        for size in [1, 1000] {
            let argv = ["t", "--page-size", &size.to_string()];
            assert_eq!(parse(&argv).unwrap().page_size, size);
        }
        for size in ["0", "-1", "1001"] {
            assert!(parse(&["t", "--page-size", size]).is_err(), "{size}");
        }
    }
}

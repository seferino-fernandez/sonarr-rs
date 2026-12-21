//! Shared clap argument validators.

/// clap value-parser rejecting an empty or whitespace-only `commands run`
/// name, so `sonarr commands run "  "` fails before any configuration or
/// network access. The name itself is passed through unchanged.
pub(crate) fn non_blank_command_name(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("command name must not be blank".to_string())
    } else {
        Ok(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parses one raw value through a core id's value parser exactly as
    /// clap would.
    fn parse(value: &str) -> Result<i32, clap::Error> {
        let matches = clap::Command::new("t")
            .arg(
                clap::Arg::new("id")
                    .value_parser(clap::value_parser!(sonarr_core::models::SeriesId))
                    .allow_negative_numbers(true),
            )
            .try_get_matches_from(["t", value])?;
        Ok(matches
            .get_one::<sonarr_core::models::SeriesId>("id")
            .expect("id was parsed")
            .get())
    }

    #[test]
    fn accepts_one_and_up() {
        assert_eq!(parse("1").expect("1 is valid"), 1);
        assert_eq!(parse("42").expect("42 is valid"), 42);
        assert_eq!(
            parse(&i32::MAX.to_string()).expect("i32::MAX is valid"),
            i32::MAX
        );
    }

    #[test]
    fn rejects_zero() {
        match parse("0") {
            Err(_) => {}
            Ok(_) => panic!("expected parse to reject 0"),
        }
    }

    #[test]
    fn rejects_negative() {
        match parse("-1") {
            Err(_) => {}
            Ok(_) => panic!("expected parse to reject -1"),
        }
    }

    #[test]
    fn command_name_rejects_blank() {
        for blank in ["", " ", "\t\n "] {
            assert_eq!(
                non_blank_command_name(blank),
                Err("command name must not be blank".to_string())
            );
        }
    }

    #[test]
    fn command_name_passes_through_unchanged() {
        assert_eq!(
            non_blank_command_name(" Backup ").as_deref(),
            Ok(" Backup ")
        );
    }
}

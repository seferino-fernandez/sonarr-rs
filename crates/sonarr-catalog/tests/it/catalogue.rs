use sonarr_catalog::{Policy, Text};

use crate::common::entries;

const PRESETS: [Policy; 11] = [
    Policy::READ,
    Policy::SEARCH,
    Policy::CLOSED_CREATE,
    Policy::CLOSED_UPDATE,
    Policy::EXTERNAL_CREATE,
    Policy::EXTERNAL_UPDATE,
    Policy::EXTERNAL_ACTION,
    Policy::DESTRUCTIVE_UPDATE,
    Policy::DESTRUCTIVE_EXTERNAL_ACTION,
    Policy::DELETE,
    Policy::PROCESS_ACTION,
];

#[test]
fn the_catalogue_lists_every_operation() {
    let expected = if cfg!(feature = "v5") { 207 } else { 202 };
    assert_eq!(entries().len(), expected);
}

#[cfg(feature = "cli")]
#[test]
fn the_cli_exposes_all_but_the_mcp_only_operations() {
    let expected = if cfg!(feature = "v5") { 194 } else { 189 };
    let faces = entries()
        .iter()
        .filter_map(crate::common::Entry::cli_path)
        .count();
    assert_eq!(faces, expected);
}

#[cfg(feature = "mcp")]
#[test]
fn the_mcp_server_exposes_all_but_the_cli_only_operations() {
    let expected = if cfg!(feature = "v5") { 148 } else { 143 };
    let faces = entries()
        .iter()
        .filter_map(crate::common::Entry::tool)
        .count();
    assert_eq!(faces, expected);
}

#[test]
fn every_policy_is_a_preset() {
    for entry in entries() {
        assert!(
            PRESETS.contains(&entry.policy()),
            "{:?} is not a preset",
            entry.policy()
        );
    }
}

#[test]
fn queued_operations_contact_external_services() {
    let queued = entries()
        .into_iter()
        .filter(|entry| entry.spec.queued)
        .collect::<Vec<_>>();
    assert_eq!(queued.len(), 11, "run, nine triggers and the manual import");
    for entry in queued {
        assert!(
            [Policy::EXTERNAL_ACTION, Policy::DESTRUCTIVE_EXTERNAL_ACTION]
                .contains(&entry.policy()),
            "a queued operation has {:?}",
            entry.policy()
        );
    }
}

#[test]
fn the_presets_carry_their_safety_meaning() {
    // (read_only, destructive, idempotent, open_world), in `PRESETS` order.
    let meanings = [
        (true, Some(false), true, false),
        (true, Some(false), true, true),
        (false, Some(false), false, false),
        (false, Some(false), true, false),
        (false, Some(false), false, true),
        (false, Some(false), true, true),
        (false, Some(false), false, true),
        (false, Some(true), true, false),
        (false, Some(true), false, true),
        (false, Some(true), true, false),
        (false, Some(true), false, false),
    ];
    for (preset, meaning) in PRESETS.into_iter().zip(meanings) {
        let actual = (
            preset.read_only,
            preset.destructive,
            preset.idempotent,
            preset.open_world,
        );
        assert_eq!(actual, meaning, "{preset:?}");
    }
}

#[test]
fn only_a_some_true_destructive_hint_is_destructive() {
    assert!(Policy::DELETE.is_destructive());
    assert!(Policy::DESTRUCTIVE_UPDATE.is_destructive());
    assert!(!Policy::EXTERNAL_ACTION.is_destructive());
    assert!(!Policy::READ.is_destructive());
}

#[test]
fn text_is_literal_or_built_on_demand() {
    assert_eq!(Text::from("about").get(), "about");
    assert_eq!(Text::Computed(|| "built".to_owned()).get(), "built");
}

#[cfg(feature = "cli")]
mod cli_face {
    use sonarr_catalog::{CliFace, Text};

    const fn face(group: &'static str, name: &'static str) -> CliFace {
        CliFace {
            group,
            name,
            shortcut: None,
            about: Text::Static("About"),
            long_about: None,
            display_order: None,
        }
    }

    #[test]
    fn a_face_path_joins_the_group_and_the_subcommand_path() {
        assert_eq!(face("group", "nested list").path(), "group nested list");
        assert_eq!(face("calendar", "list").path(), "calendar list");
    }

    #[test]
    fn a_face_command_is_named_by_its_leaf_with_its_help() {
        let mut long = face("group", "nested list");
        long.long_about = Some("Long help");
        long.display_order = Some(3);
        let command = long.command();
        assert_eq!(command.get_name(), "list");
        let about = command.get_about().map(ToString::to_string);
        assert_eq!(about.as_deref(), Some("About"));
        let long_about = command.get_long_about().map(ToString::to_string);
        assert_eq!(long_about.as_deref(), Some("Long help"));
        assert_eq!(command.get_display_order(), 3);
        let short = face("calendar", "list").command();
        assert_eq!(short.get_name(), "list");
        assert!(short.get_long_about().is_none());
    }
}

#[cfg(feature = "cli")]
#[test]
fn cli_paths_are_unique() {
    let mut paths = entries()
        .iter()
        .filter_map(crate::common::Entry::cli_path)
        .collect::<Vec<_>>();
    let count = paths.len();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), count);
}

#[cfg(feature = "cli")]
#[test]
fn every_cli_face_is_a_subcommand_of_its_group() {
    for entry in entries() {
        let Some(cli) = entry.spec.adapters.cli else {
            continue;
        };
        assert!(
            !cli.name.is_empty() && cli.name.split(' ').all(|word| !word.is_empty()),
            "{:?} in {}",
            cli.name,
            cli.group
        );
    }
}

#[cfg(feature = "cli")]
#[test]
fn groups_list_their_operations_contiguously() {
    let mut seen: Vec<&str> = Vec::new();
    for entry in entries() {
        let Some(cli) = entry.spec.adapters.cli else {
            continue;
        };
        if seen.last() != Some(&cli.group) {
            assert!(!seen.contains(&cli.group), "{} is split", cli.group);
            seen.push(cli.group);
        }
    }
}

#[cfg(feature = "mcp")]
#[test]
fn tool_names_are_unique() {
    let mut names = entries()
        .iter()
        .filter_map(crate::common::Entry::tool)
        .collect::<Vec<_>>();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}

/// Operations one adapter leaves out, matched by CLI path prefix or tool
/// name, with the reason.
#[cfg(all(feature = "cli", feature = "mcp"))]
fn single_face_operations() -> [(&'static str, &'static str); 12] {
    const KIND: &str = "the MCP server serves every provider kind through one tool keyed by `kind`";
    const SECTION: &str =
        "the MCP server serves every settings section through one tool keyed by `section`";
    [
        ("indexers ", KIND),
        ("download-clients ", KIND),
        ("notifications ", KIND),
        ("import-lists ", KIND),
        ("metadata ", KIND),
        ("settings get ", SECTION),
        ("settings update ", SECTION),
        (
            "language-profiles get",
            "the MCP server only lists the v3-only language profiles",
        ),
        (
            "series list",
            "the CLI shows the whole library; the MCP server reads it a page at a time",
        ),
        (
            "sonarr_list_series",
            "the MCP server's paged form of `series list`, which decodes only the page asked for",
        ),
        (
            "queue get",
            "Sonarr has no queue-item endpoint; the CLI finds the item in the full queue",
        ),
        (
            "sonarr_",
            "the CLI serves each provider kind and settings section as its own command",
        ),
    ]
}

#[cfg(all(feature = "cli", feature = "mcp"))]
#[test]
fn every_operation_has_both_faces_unless_listed_with_a_reason() {
    let listed = |name: &str| {
        single_face_operations()
            .iter()
            .any(|(prefix, _)| name.starts_with(prefix))
    };
    let mut cli_only = 0_usize;
    let mut mcp_only = Vec::new();
    for entry in entries() {
        match (entry.cli_path(), entry.tool()) {
            (Some(_), Some(_)) => {}
            (Some(path), None) => {
                assert!(listed(&path), "{path} has no tool");
                cli_only = cli_only.saturating_add(1);
            }
            (None, Some(tool)) => {
                assert!(listed(tool), "{tool} has no command");
                mcp_only.push(tool);
            }
            (None, None) => panic!("an operation has no face"),
        }
    }
    assert_eq!(
        cli_only, 59,
        "provider, settings, series list and two v3 commands"
    );
    mcp_only.sort_unstable();
    assert_eq!(
        mcp_only,
        [
            "sonarr_bulk_delete_providers",
            "sonarr_bulk_edit_providers",
            "sonarr_create_provider",
            "sonarr_delete_provider",
            "sonarr_get_provider",
            "sonarr_get_provider_schema",
            "sonarr_get_settings",
            "sonarr_list_providers",
            "sonarr_list_series",
            "sonarr_test_all_providers",
            "sonarr_test_provider",
            "sonarr_update_provider",
            "sonarr_update_settings",
        ]
    );
}

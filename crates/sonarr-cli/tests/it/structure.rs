//! The command tree: every leaf, its help, and clap's own consistency checks.

use std::process::ExitCode;

use sonarr_core::env::MapEnv;

/// Every leaf of the `sonarr` command tree without `v5`.
const LEAVES: &[&str] = &[
    "calendar list",
    "status",
    "series list",
    "series get",
    "series lookup",
    "series add",
    "series update",
    "series monitor",
    "series season-pass",
    "series delete",
    "series bulk-edit",
    "series bulk-delete",
    "series rename-preview",
    "episodes list",
    "episodes get",
    "episodes monitor",
    "episode-files list",
    "episode-files get",
    "episode-files update",
    "episode-files bulk-edit",
    "episode-files delete",
    "episode-files bulk-delete",
    "system status",
    "system api-info",
    "system health",
    "system disk-space",
    "system restart",
    "system shutdown",
    "tasks list",
    "tasks get",
    "logs list",
    "logs files",
    "logs file",
    "quality-profiles list",
    "quality-profiles get",
    "quality-profiles create",
    "quality-profiles update",
    "quality-profiles delete",
    "quality-profiles schema",
    "language-profiles list",
    "language-profiles get",
    "root-folders list",
    "root-folders get",
    "root-folders create",
    "root-folders delete",
    "tags list",
    "tags get",
    "tags create",
    "tags delete",
    "tags details",
    "tags detail",
    "tags update",
    "backups list",
    "backups delete",
    "backups restore",
    "updates list",
    "languages list",
    "indexer-flags list",
    "wanted missing",
    "wanted cutoff",
    "queue list",
    "queue status",
    "queue get",
    "queue grab",
    "queue bulk-grab",
    "queue delete",
    "queue bulk-delete",
    "history list",
    "history series",
    "history retry",
    "blocklist list",
    "blocklist delete",
    "blocklist clear",
    "commands list",
    "commands get",
    "commands cancel",
    "commands series-search",
    "commands episode-search",
    "commands season-search",
    "commands missing-search",
    "commands cutoff-search",
    "commands refresh",
    "commands rescan",
    "commands rss-sync",
    "commands rename",
    "commands run",
    "releases search",
    "releases grab",
    "releases parse",
    "manual-import list",
    "manual-import reprocess",
    "manual-import commit",
    "indexers list",
    "indexers get",
    "indexers schema",
    "indexers create",
    "indexers update",
    "indexers bulk-edit",
    "indexers bulk-delete",
    "indexers test",
    "indexers test-all",
    "indexers delete",
    "download-clients list",
    "download-clients get",
    "download-clients schema",
    "download-clients create",
    "download-clients update",
    "download-clients bulk-edit",
    "download-clients bulk-delete",
    "download-clients test",
    "download-clients test-all",
    "download-clients delete",
    "notifications list",
    "notifications get",
    "notifications schema",
    "notifications create",
    "notifications update",
    "notifications test",
    "notifications test-all",
    "notifications delete",
    "import-lists list",
    "import-lists get",
    "import-lists schema",
    "import-lists create",
    "import-lists update",
    "import-lists bulk-edit",
    "import-lists bulk-delete",
    "import-lists test",
    "import-lists test-all",
    "import-lists delete",
    "metadata list",
    "metadata get",
    "metadata schema",
    "metadata create",
    "metadata update",
    "metadata test",
    "metadata test-all",
    "metadata delete",
    "exclusions list",
    "exclusions get",
    "exclusions create",
    "exclusions update",
    "exclusions delete",
    "exclusions bulk-delete",
    "custom-formats list",
    "custom-formats get",
    "custom-formats schema",
    "custom-formats create",
    "custom-formats update",
    "custom-formats delete",
    "custom-formats bulk-edit",
    "custom-formats bulk-delete",
    "auto-tagging list",
    "auto-tagging get",
    "auto-tagging schema",
    "auto-tagging create",
    "auto-tagging update",
    "auto-tagging delete",
    "remote-path-mappings list",
    "remote-path-mappings get",
    "remote-path-mappings create",
    "remote-path-mappings update",
    "remote-path-mappings delete",
    "settings get naming",
    "settings update naming",
    "settings naming-examples",
    "settings get media-management",
    "settings update media-management",
    "settings get indexer",
    "settings update indexer",
    "settings get download-client",
    "settings update download-client",
    "settings get import-list",
    "settings update import-list",
    "delay-profiles list",
    "delay-profiles get",
    "delay-profiles create",
    "delay-profiles update",
    "delay-profiles delete",
    "delay-profiles reorder",
    "release-profiles list",
    "release-profiles get",
    "release-profiles create",
    "release-profiles update",
    "release-profiles delete",
    "quality-definitions list",
    "quality-definitions get",
    "quality-definitions update",
    "quality-definitions bulk-edit",
    "quality-definitions limits",
    "completions",
    "man",
];

/// Leaves that exist only with `v5`.
const V5_LEAVES: &[&str] = &[
    "series season-update",
    "history season",
    "history episode",
    "statistics get",
    "releases decisions",
];

fn expected_leaves() -> Vec<String> {
    let mut leaves = LEAVES
        .iter()
        .map(|leaf| (*leaf).to_owned())
        .collect::<Vec<_>>();
    if cfg!(feature = "v5") {
        leaves.extend(V5_LEAVES.iter().map(|leaf| (*leaf).to_owned()));
    }
    leaves.sort();
    leaves
}

fn leaves(command: &clap::Command, prefix: &str, into: &mut Vec<String>) {
    for sub in command.get_subcommands() {
        let path = if prefix.is_empty() {
            sub.get_name().to_owned()
        } else {
            format!("{prefix} {}", sub.get_name())
        };
        if sub.has_subcommands() {
            leaves(sub, &path, into);
        } else {
            into.push(path);
        }
    }
}

fn actual_leaves() -> Vec<String> {
    let mut found = Vec::new();
    leaves(&sonarr_cli::command(), "", &mut found);
    found.sort();
    found
}

#[test]
fn the_tree_has_exactly_the_approved_leaves() {
    assert_eq!(actual_leaves(), expected_leaves());
}

#[test]
fn clap_accepts_the_tree() {
    sonarr_cli::command().debug_assert();
}

#[test]
fn every_leaf_renders_its_help() {
    for leaf in actual_leaves() {
        let mut argv = vec!["sonarr"];
        argv.extend(leaf.split(' '));
        argv.push("--help");
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = sonarr_cli::run_with_env(
            &argv,
            &MapEnv::new(),
            &mut out,
            &mut err,
            &mut std::io::empty(),
        );
        let out = String::from_utf8(out).unwrap();
        assert_eq!(
            code,
            ExitCode::SUCCESS,
            "{leaf}: {}",
            String::from_utf8_lossy(&err)
        );
        assert!(
            out.contains(&format!("Usage: sonarr {leaf}")),
            "{leaf}: {out}"
        );
        assert!(out.contains("Global options:"), "{leaf}: {out}");
    }
}

#[test]
fn every_group_needs_a_subcommand() {
    fn check(command: &clap::Command) {
        for sub in command
            .get_subcommands()
            .filter(|sub| sub.has_subcommands())
        {
            assert!(sub.is_subcommand_required_set(), "{}", sub.get_name());
            check(sub);
        }
    }
    check(&sonarr_cli::command());
}

#[test]
fn global_options_show_where_their_environment_variables_are() {
    let mut help = Vec::new();
    sonarr_cli::command().write_long_help(&mut help).unwrap();
    let help = String::from_utf8(help).unwrap();
    assert!(help.contains("Global options:"), "{help}");
    for (flag, variable) in [
        ("--config", "[env: SONARR_CONFIG]"),
        ("--base-url", "[env: SONARR_BASE_URL]"),
        ("--api-key", "[env: SONARR_API_KEY]"),
    ] {
        let line = help
            .lines()
            .position(|line| line.contains(flag))
            .unwrap_or_else(|| panic!("{flag} missing"));
        let entry = help
            .lines()
            .skip(line)
            .take(6)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(entry.contains(variable), "{flag}: {entry}");
    }
    for flag in ["-o, --output", "-y, --yes", "-v, --verbose", "-q, --quiet"] {
        assert!(help.contains(flag), "{flag}: {help}");
    }
}

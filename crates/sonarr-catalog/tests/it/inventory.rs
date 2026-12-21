//! The catalogue against the surfaces the CLI and MCP server expose.

#[cfg(feature = "mcp")]
mod tools {
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;
    use std::path::PathBuf;

    use serde::Deserialize;
    use sonarr_catalog::Policy;

    use crate::common::entries;

    /// A tool as the committed inventory snapshot lists it.
    struct Tool {
        title: String,
        /// `ro`, `destr`, `idem` and `open` hints, `Some(false)` written as
        /// `no-` and the abbreviation, absent ones left out.
        hints: [Option<bool>; 4],
    }

    impl Tool {
        fn matches(&self, policy: Policy) -> bool {
            self.hints
                == [
                    Some(policy.read_only),
                    policy.destructive,
                    Some(policy.idempotent),
                    Some(policy.open_world),
                ]
        }
    }

    /// The body of the committed MCP snapshot `name`, without its insta
    /// header.
    fn snapshot_body(name: &str) -> Result<String, Box<dyn Error>> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../sonarr-mcp/tests/it/snapshots")
            .join(format!("it__listing__{name}.snap"));
        let text = std::fs::read_to_string(&path)?;
        let (_, body) = text
            .split_once("\n---\n")
            .ok_or("the snapshot has no header")?;
        Ok(body.to_owned())
    }

    /// The tools the inventory snapshot of this build lists, by name.
    fn snapshot(read_only: bool) -> Result<BTreeMap<String, Tool>, Box<dyn Error>> {
        let mode = match (read_only, cfg!(feature = "v5")) {
            (false, false) => "inventory",
            (true, false) => "inventory_read_only",
            (false, true) => "inventory_v5",
            (true, true) => "inventory_read_only_v5",
        };
        let mut tools = BTreeMap::new();
        for line in snapshot_body(mode)?.lines().skip(1) {
            let [name, _, title, hints, ..] = line.split(" | ").collect::<Vec<_>>()[..] else {
                return Err(format!("not an inventory line: {line}").into());
            };
            let mut flags = [None; 4];
            for hint in hints.split(',') {
                let (value, abbreviation) = match hint.strip_prefix("no-") {
                    Some(abbreviation) => (false, abbreviation),
                    None => (true, hint),
                };
                let slot = ["ro", "destr", "idem", "open"]
                    .iter()
                    .position(|known| *known == abbreviation)
                    .and_then(|slot| flags.get_mut(slot))
                    .ok_or_else(|| format!("unknown hint {hint} in {line}"))?;
                *slot = Some(value);
            }
            tools.insert(
                name.to_owned(),
                Tool {
                    title: title.to_owned(),
                    hints: flags,
                },
            );
        }
        Ok(tools)
    }

    #[derive(Deserialize)]
    struct ToolList {
        tools: Vec<Listed>,
    }

    /// A tool as the committed full `tools/list` snapshot advertises it.
    #[derive(Deserialize)]
    struct Listed {
        name: String,
        title: String,
        description: String,
        annotations: Titled,
    }

    #[derive(Deserialize)]
    struct Titled {
        title: String,
    }

    /// The tools the committed full `tools/list` snapshot of the default
    /// build advertises, by name.
    fn full_listing() -> Result<BTreeMap<String, Listed>, Box<dyn Error>> {
        let list: ToolList = serde_json::from_str(&snapshot_body("tools_list")?)?;
        Ok(list
            .tools
            .into_iter()
            .map(|tool| (tool.name.clone(), tool))
            .collect())
    }

    #[test]
    fn every_tool_is_advertised_with_its_names_and_policy() {
        let advertised = snapshot(false).unwrap();
        for entry in entries() {
            let Some(mcp) = entry.spec.adapters.mcp else {
                continue;
            };
            let tool = advertised
                .get(mcp.name)
                .unwrap_or_else(|| panic!("{} is not advertised", mcp.name));
            assert_eq!(mcp.title, tool.title, "{}", mcp.name);
            assert!(tool.matches(entry.policy()), "{}", mcp.name);
        }
    }

    /// Only the default build's full listing is committed, so tools that
    /// need `v5` are checked by the inventory alone.
    #[test]
    fn every_default_tool_is_listed_with_its_description_and_annotation_title() {
        let listed = full_listing().unwrap();
        let default_tools = snapshot(false)
            .unwrap()
            .into_keys()
            .filter(|name| !V5_TOOLS.contains(&name.as_str()))
            .collect::<BTreeSet<_>>();
        assert_eq!(
            listed.keys().cloned().collect::<BTreeSet<_>>(),
            default_tools
        );
        for entry in entries() {
            let Some(mcp) = entry.spec.adapters.mcp else {
                continue;
            };
            let Some(tool) = listed.get(mcp.name) else {
                continue;
            };
            assert_eq!(mcp.title, tool.title, "{}", mcp.name);
            assert_eq!(mcp.title, tool.annotations.title, "{}", mcp.name);
            assert_eq!(mcp.description.get(), tool.description, "{}", mcp.name);
        }
    }

    /// The tools that exist only with `v5`.
    const V5_TOOLS: [&str; 5] = [
        "sonarr_get_statistics",
        "sonarr_list_episode_history",
        "sonarr_list_release_decisions",
        "sonarr_list_season_history",
        "sonarr_update_season",
    ];

    #[test]
    fn titles_are_sentence_case() {
        for entry in entries() {
            let Some(mcp) = entry.spec.adapters.mcp else {
                continue;
            };
            let mut words = mcp.title.split(' ');
            let first = words.next().unwrap_or_default();
            assert!(first.starts_with(char::is_uppercase), "{}", mcp.title);
            for word in words {
                let acronym = word.len() > 1 && word.chars().all(char::is_uppercase);
                let proper = word == "Sonarr";
                assert!(
                    acronym || proper || word.starts_with(char::is_lowercase),
                    "{}",
                    mcp.title
                );
            }
        }
    }

    fn catalogued_tools(read_only: bool) -> Vec<&'static str> {
        let mut tools = entries()
            .iter()
            .filter(|entry| !read_only || entry.policy().read_only)
            .filter_map(crate::common::Entry::tool)
            .collect::<Vec<_>>();
        tools.sort_unstable();
        tools
    }

    #[test]
    fn every_advertised_tool_is_one_operation() {
        for read_only in [false, true] {
            let advertised = snapshot(read_only).unwrap();
            let names = advertised.keys().map(String::as_str).collect::<Vec<_>>();
            assert_eq!(catalogued_tools(read_only), names, "read-only: {read_only}");
        }
    }

    #[test]
    fn the_catalogue_has_as_many_tools_as_the_server_advertises() {
        let (all, read_only) = if cfg!(feature = "v5") {
            (148, 71)
        } else {
            (143, 67)
        };
        assert_eq!(catalogued_tools(false).len(), all);
        assert_eq!(catalogued_tools(true).len(), read_only);
    }

    #[test]
    fn read_only_mode_lists_exactly_the_read_only_tools() {
        let read_only = snapshot(true).unwrap();
        for entry in entries() {
            let Some(mcp) = entry.spec.adapters.mcp else {
                continue;
            };
            assert_eq!(
                read_only.contains_key(mcp.name),
                entry.policy().read_only,
                "{}",
                mcp.name
            );
        }
    }
}

#[cfg(feature = "cli")]
mod commands {
    use crate::common::entries;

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

    /// Every leaf of the `sonarr` command tree.
    fn current_leaves() -> Vec<&'static str> {
        let mut leaves = LEAVES.to_vec();
        if cfg!(feature = "v5") {
            leaves.extend([
                "series season-update",
                "history season",
                "history episode",
                "releases decisions",
                "statistics get",
            ]);
        }
        leaves
    }

    /// Leaves that run no Sonarr operation, with the reason.
    fn cli_only_leaves() -> [(&'static str, &'static str); 2] {
        [
            ("completions", "generates a shell completion script locally"),
            ("man", "generates man pages locally"),
        ]
    }

    #[test]
    fn every_current_leaf_is_one_cli_face_a_shortcut_or_a_cli_only_leaf() {
        let mut covered = Vec::new();
        for entry in entries() {
            let Some(cli) = entry.spec.adapters.cli else {
                continue;
            };
            covered.push(cli.path());
            covered.extend(cli.shortcut.map(str::to_owned));
        }
        covered.extend(cli_only_leaves().map(|(leaf, _)| leaf.to_owned()));
        let mut leaves = current_leaves()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        covered.sort();
        leaves.sort();
        assert_eq!(covered, leaves);
    }

    #[test]
    fn only_system_status_has_a_shortcut() {
        let shortcuts = entries()
            .iter()
            .filter_map(|entry| entry.spec.adapters.cli)
            .filter_map(|cli| cli.shortcut.map(|shortcut| (cli.path(), shortcut)))
            .collect::<Vec<_>>();
        assert_eq!(shortcuts, [("system status".to_owned(), "status")]);
    }
}

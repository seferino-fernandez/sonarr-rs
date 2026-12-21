//! What the server advertises: the tool list, its instructions and the
//! tool names its README and descriptions mention.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sonarr_catalog::{Operation, Visitor, visit};

use crate::common::memory;
use crate::common::{Client, Mcp, read_only};

/// The `v5` feature's tools, which the README names even when the feature
/// is off and they are not registered.
#[cfg(not(feature = "v5"))]
const V5_ONLY_TOOLS: &[&str] = &[
    "sonarr_get_statistics",
    "sonarr_list_season_history",
    "sonarr_list_episode_history",
    "sonarr_update_season",
    "sonarr_list_release_decisions",
];

/// The whole `tools/list` result, as `settings` advertise it.
async fn tools_list(read_only_mode: bool) -> Value {
    let settings = if read_only_mode {
        read_only()
    } else {
        sonarr_mcp::McpConfig::default()
    };
    Mcp::open(&memory(), settings, Client::Eliciting)
        .result("tools/list", json!({}))
        .await
}

#[cfg(not(feature = "v5"))]
#[tokio::test]
async fn tools_list_snapshot() {
    insta::assert_json_snapshot!("tools_list", tools_list(false).await);
}

/// The CLI path of each tool's operation, by tool name.
fn cli_paths() -> BTreeMap<&'static str, String> {
    struct Paths(BTreeMap<&'static str, String>);
    impl Visitor for Paths {
        fn operation<O: Operation>(&mut self) {
            if let (Some(mcp), Some(cli)) = (O::SPEC.adapters.mcp, O::SPEC.adapters.cli) {
                self.0.insert(mcp.name, cli.path());
            }
        }
    }
    let mut paths = Paths(BTreeMap::new());
    visit(&mut paths);
    paths.0
}

/// A hint as the inventory shows it: its abbreviation when set, `no-` and
/// the abbreviation when cleared, nothing when absent.
fn hint(annotations: &Value, key: &str, abbreviation: &str) -> Option<String> {
    match annotations.get(key).and_then(Value::as_bool) {
        Some(true) => Some(abbreviation.to_owned()),
        Some(false) => Some(format!("no-{abbreviation}")),
        None => None,
    }
}

/// The names in a JSON array or the keys of a JSON object, comma-separated,
/// or `-` when there are none.
fn names(value: &Value) -> String {
    let names = match value {
        Value::Object(map) => map.keys().map(String::as_str).collect::<Vec<_>>(),
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    };
    if names.is_empty() {
        "-".to_owned()
    } else {
        names.join(",")
    }
}

/// One line per advertised tool, in `tools/list` order:
/// `name | CLI path | title | hints | properties | required`.
async fn inventory(read_only_mode: bool) -> String {
    let paths = cli_paths();
    let list = tools_list(read_only_mode).await;
    let mut lines =
        vec!["name | CLI path | title | ro,destr,idem,open | properties | required".to_owned()];
    let tools = list.get("tools").and_then(Value::as_array);
    for tool in tools.into_iter().flatten() {
        let field = |pointer: &str| tool.pointer(pointer).unwrap_or(&Value::Null);
        let name = field("/name").as_str().unwrap_or_default();
        let annotations = field("/annotations");
        let hints = [
            ("readOnlyHint", "ro"),
            ("destructiveHint", "destr"),
            ("idempotentHint", "idem"),
            ("openWorldHint", "open"),
        ]
        .into_iter()
        .filter_map(|(key, abbreviation)| hint(annotations, key, abbreviation))
        .collect::<Vec<_>>()
        .join(",");
        lines.push(format!(
            "{name} | {} | {} | {hints} | {} | {}",
            paths.get(name).map_or("-", String::as_str),
            field("/title").as_str().unwrap_or_default(),
            names(field("/inputSchema/properties")),
            names(field("/inputSchema/required")),
        ));
    }
    lines.join("\n")
}

#[cfg(not(feature = "v5"))]
#[tokio::test]
async fn inventory_snapshot() {
    insta::assert_snapshot!("inventory", inventory(false).await);
}

#[cfg(not(feature = "v5"))]
#[tokio::test]
async fn inventory_read_only_snapshot() {
    insta::assert_snapshot!("inventory_read_only", inventory(true).await);
}

#[cfg(feature = "v5")]
#[tokio::test]
async fn inventory_v5_snapshot() {
    insta::assert_snapshot!("inventory_v5", inventory(false).await);
}

#[cfg(feature = "v5")]
#[tokio::test]
async fn inventory_read_only_v5_snapshot() {
    insta::assert_snapshot!("inventory_read_only_v5", inventory(true).await);
}

/// The default build's `tools/list` snapshot, without its insta header.
#[cfg(feature = "v5")]
#[expect(
    clippy::expect_used,
    reason = "the checked-in snapshot is an insta header followed by JSON"
)]
fn default_tools_list_snapshot() -> Value {
    let snapshot = include_str!("snapshots/it__listing__tools_list.snap");
    // The header is a `---`-fenced front matter block; the JSON follows it.
    let body = snapshot
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(_, body)| body)
        .expect("the snapshot starts with an insta header");
    serde_json::from_str(body).expect("the snapshot body is JSON")
}

#[cfg(feature = "v5")]
#[tokio::test]
async fn v5_tools_list_adds_exactly_the_v5_tools_to_the_default() {
    fn names(list: &Value) -> BTreeSet<String> {
        list["tools"]
            .as_array()
            .expect("tools/list has a tools array")
            .iter()
            .map(|tool| tool["name"].as_str().expect("a tool has a name").to_owned())
            .collect()
    }
    let v5 = names(&tools_list(false).await);
    let default = names(&default_tools_list_snapshot());
    assert!(
        default.is_subset(&v5),
        "v5 drops tools: {:?}",
        default.difference(&v5)
    );
    let added: BTreeSet<&str> = v5.difference(&default).map(String::as_str).collect();
    assert_eq!(
        added,
        BTreeSet::from([
            "sonarr_get_statistics",
            "sonarr_list_episode_history",
            "sonarr_list_release_decisions",
            "sonarr_list_season_history",
            "sonarr_update_season",
        ])
    );
}

/// The names of every registered tool.
async fn registered_tool_names() -> BTreeSet<String> {
    Mcp::over(&memory())
        .tool_names()
        .await
        .into_iter()
        .collect()
}

/// Every word in `text` that starts with `sonarr_`, where a word is a
/// maximal run of `[a-z0-9_*]` characters with any markdown emphasis
/// stripped. Words still containing `*` are name patterns such as
/// `sonarr_get_*_config`; the rest are tool names. A pattern counts as
/// valid when it matches at least one registered tool, and it never counts
/// as a mention of any tool.
fn mentioned_words(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '*'))
        .map(strip_emphasis)
        .filter(|word| word.starts_with("sonarr_"))
        .collect()
}

/// Strips markdown emphasis from `word`: its leading run of `*`, and up to
/// as many trailing `*`. A glob star inside or at the end of a name, as in
/// `sonarr_list_*`, has no leading counterpart and is kept.
fn strip_emphasis(word: &str) -> &str {
    let leading = word.chars().take_while(|&c| c == '*').count();
    let mut inner = word.trim_start_matches('*');
    for _ in 0..leading {
        match inner.strip_suffix('*') {
            Some(rest) => inner = rest,
            None => break,
        }
    }
    inner
}

/// Whether `name` matches `pattern`, where each `*` stands for any run of
/// characters.
fn matches_pattern(pattern: &str, name: &str) -> bool {
    let mut parts: Vec<&str> = pattern.split('*').collect();
    let last = parts.pop().unwrap_or_default();
    let Some((first, middle)) = parts.split_first() else {
        return name == last;
    };
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    for part in middle {
        let Some((_, after)) = rest.split_once(part) else {
            return false;
        };
        rest = after;
    }
    rest.ends_with(last)
}

#[test]
fn mentioned_words_strip_emphasis_but_keep_glob_stars() {
    let text = "See **sonarr_a_b** and *sonarr_c*; `sonarr_list_*` and \
                `sonarr_get_*_schema` are patterns.";
    let expected: BTreeSet<&str> = [
        "sonarr_a_b",
        "sonarr_c",
        "sonarr_list_*",
        "sonarr_get_*_schema",
    ]
    .into();
    assert_eq!(mentioned_words(text), expected);
}

#[test]
fn patterns_match_only_names_of_their_shape() {
    assert!(matches_pattern(
        "sonarr_get_*_schema",
        "sonarr_get_provider_schema"
    ));
    assert!(matches_pattern("sonarr_list_*", "sonarr_list_tags"));
    assert!(matches_pattern("sonarr_list_tags", "sonarr_list_tags"));
    assert!(!matches_pattern(
        "sonarr_get_*_schema",
        "sonarr_get_provider"
    ));
    assert!(!matches_pattern(
        "sonarr_get_*_schema",
        "sonarr_list_provider_schema"
    ));
    assert!(!matches_pattern("sonarr_*_a_*_b", "sonarr_x_b_a"));
}

#[tokio::test]
async fn readme_names_only_registered_tools() {
    let readme = include_str!("../../README.md");
    let names = mentioned_words(readme);
    assert!(!names.is_empty(), "README must name tools");
    let registered = registered_tool_names().await;
    let unknown: Vec<_> = names
        .into_iter()
        .filter(|name| !registered.contains(*name))
        .collect();
    #[cfg(not(feature = "v5"))]
    let unknown: Vec<_> = unknown
        .into_iter()
        .filter(|name| !V5_ONLY_TOOLS.contains(name))
        .collect();
    assert!(
        unknown.is_empty(),
        "README names unregistered tools: {unknown:?}"
    );
}

/// The instructions keep to the rules every tool shares; guidance for one
/// tool lives in its description.
#[tokio::test]
async fn instructions_state_shared_rules_in_under_2_kib_and_name_no_tool() {
    let initialized = Mcp::over(&memory())
        .result(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "it", "version": "0"},
            }),
        )
        .await;
    let instructions = initialized["instructions"].as_str().unwrap();
    assert!(instructions.len() < 2048, "{} bytes", instructions.len());
    assert!(!instructions.contains("sonarr_"));
    let text = instructions.to_lowercase();
    for rule in ["read-only", "confirm", "command", "page_size", "verbose"] {
        assert!(text.contains(rule), "{rule}");
    }
}

#[tokio::test]
async fn descriptions_name_only_registered_tools() {
    let registered = registered_tool_names().await;
    for tool in Mcp::over(&memory()).tools().await {
        let description = tool["description"].as_str().unwrap_or_default();
        for word in mentioned_words(description) {
            let known = if word.contains('*') {
                registered.iter().any(|name| matches_pattern(word, name))
            } else {
                registered.contains(word)
            };
            assert!(known, "{} names {word}", tool["name"]);
        }
    }
}

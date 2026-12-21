//! The `sonarr` command tree, generated from the operation catalogue.
//!
//! Every Sonarr command, its path, help and position come from the catalogue's
//! CLI faces; its arguments come from the leaf of the same path in
//! [`Command`], which also reads the matches back.

use std::borrow::Cow;

use clap::{Args as _, Subcommand as _};
use sonarr_catalog::{CliFace, Operation, Policy, Visitor};

use crate::cli::{Command, Globals};

/// Commands that run locally and call no Sonarr operation.
const LOCAL: [&str; 2] = ["completions", "man"];

/// The whole command tree.
pub(crate) fn command() -> clap::Command {
    // The globals' derive sets the command's help from their doc comment,
    // so the root's own help is set after them.
    let root = Globals::augment_args(clap::Command::new("sonarr"))
        .about("Sonarr from the terminal")
        .version(env!("CARGO_PKG_VERSION"))
        .color(clap::ColorChoice::Auto)
        .subcommand_required(true)
        .arg_required_else_help(true);
    let mut tree = Tree {
        root,
        arguments: Command::augment_subcommands(clap::Command::new("sonarr")),
    };
    sonarr_catalog::visit(&mut tree);
    let Tree {
        root: mut generated,
        arguments,
    } = tree;
    for name in LOCAL {
        if let Some(local) = arguments.find_subcommand(name) {
            generated = generated.subcommand(local.clone());
        }
    }
    generated
}

/// What the catalogue says about the operation behind a command.
pub(crate) struct Found {
    /// What the operation does to Sonarr's state.
    pub(crate) policy: Policy,
    /// The command's one-line help.
    pub(crate) about: Cow<'static, str>,
    /// Whether the output is shown only as JSON.
    pub(crate) json_only: bool,
}

/// The operation behind the command at `path` (such as `series delete`);
/// `None` for a local command.
pub(crate) fn operation(path: &str) -> Option<Found> {
    let mut find = Find { path, found: None };
    sonarr_catalog::visit(&mut find);
    find.found
}

/// The space-separated subcommand path `matches` selected.
pub(crate) fn path(matches: &clap::ArgMatches) -> String {
    let mut words = Vec::new();
    let mut current = matches;
    while let Some((name, next)) = current.subcommand() {
        words.push(name);
        current = next;
    }
    words.join(" ")
}

/// Builds the tree one catalogue operation at a time.
struct Tree {
    root: clap::Command,
    /// The leaves' arguments, under the same paths as the catalogue's.
    arguments: clap::Command,
}

impl Visitor for Tree {
    fn operation<O: Operation>(&mut self) {
        let Some(face) = O::SPEC.adapters.cli else {
            return;
        };
        let words = std::iter::once(face.group)
            .chain(face.name.split(' '))
            .collect::<Vec<_>>();
        let leaf = leaf(&face, find(&self.arguments, &words));
        let shortcut = face.shortcut.map(|name| {
            leaf.clone().name(name).about(format!(
                "{} (shortcut for `{}`)",
                face.about.get(),
                face.path()
            ))
        });
        let root = std::mem::take(&mut self.root);
        let root = insert(root, Some(&self.arguments), &words, leaf, "");
        self.root = match shortcut {
            Some(shortcut) => root.subcommand(shortcut),
            None => root,
        };
    }
}

/// Finds the operation behind a command path or shortcut.
struct Find<'a> {
    path: &'a str,
    found: Option<Found>,
}

impl Visitor for Find<'_> {
    fn operation<O: Operation>(&mut self) {
        let Some(face) = O::SPEC.adapters.cli else {
            return;
        };
        if self.found.is_none() && (face.path() == self.path || face.shortcut == Some(self.path)) {
            self.found = Some(Found {
                policy: O::SPEC.policy,
                about: face.about.get(),
                json_only: O::JSON_ONLY,
            });
        }
    }
}

/// The command at `words` below `command`.
fn find<'a>(command: &'a clap::Command, words: &[&str]) -> Option<&'a clap::Command> {
    words
        .iter()
        .try_fold(command, |command, word| command.find_subcommand(word))
}

/// Adds `leaf` at `words` below `parent`, creating the groups on the way.
/// `prefix` is `parent`'s path below the root.
fn insert(
    parent: clap::Command,
    arguments: Option<&clap::Command>,
    words: &[&'static str],
    leaf: clap::Command,
    prefix: &str,
) -> clap::Command {
    let [first, rest @ ..] = words else {
        return parent;
    };
    if rest.is_empty() {
        return parent.subcommand(leaf);
    }
    let arguments = arguments.and_then(|command| command.find_subcommand(first));
    let path = if prefix.is_empty() {
        (*first).to_owned()
    } else {
        format!("{prefix} {first}")
    };
    let parent = if parent.find_subcommand(first).is_some() {
        parent
    } else {
        parent.subcommand(group(first, arguments, &path))
    };
    parent.mut_subcommand(first, |child| insert(child, arguments, rest, leaf, &path))
}

/// A command that only groups subcommands, with the help of its counterpart
/// in [`Command`].
fn group(name: &'static str, arguments: Option<&clap::Command>, path: &str) -> clap::Command {
    let mut group = clap::Command::new(name)
        .subcommand_required(true)
        .arg_required_else_help(true);
    if let Some(about) = arguments.and_then(clap::Command::get_about) {
        group = group.about(about.clone());
    }
    if let Some(long_about) = arguments.and_then(clap::Command::get_long_about) {
        group = group.long_about(long_about.clone());
    }
    with_examples(group, path)
}

/// The catalogue's leaf command with the arguments of its counterpart in
/// [`Command`].
fn leaf(face: &CliFace, arguments: Option<&clap::Command>) -> clap::Command {
    let mut leaf = face.command();
    if let Some(arguments) = arguments {
        for arg in arguments.get_arguments() {
            leaf = leaf.arg(arg.clone());
        }
        for group in arguments.get_groups() {
            leaf = leaf.group(group.clone());
        }
    }
    with_examples(leaf, &face.path())
}

fn with_examples(command: clap::Command, path: &str) -> clap::Command {
    match examples(path) {
        Some(examples) => command.after_long_help(examples),
        None => command,
    }
}

/// Usage examples shown by `--help` on the commands people reach for first.
fn examples(path: &str) -> Option<&'static str> {
    Some(match path {
        "series list" => {
            "Examples:\n  sonarr series list\n  sonarr series list --tvdb-id 81189\n  sonarr -o json series list"
        }
        "series get" => "Examples:\n  sonarr series get 12\n  sonarr -o json series get 12",
        "series add" => {
            "Examples:\n  sonarr series lookup 'the expanse'\n  sonarr series add tvdbid:280619 --quality-profile-id 1 --root-folder /tv --monitored"
        }
        "series delete" => {
            "Examples:\n  sonarr series delete 12\n  sonarr --yes series delete 12 --delete-files"
        }
        "queue list" => {
            "Examples:\n  sonarr queue list\n  sonarr queue list --page 2 --page-size 100\n  sonarr -o csv queue list --status downloading"
        }
        "releases search" => {
            "Examples:\n  sonarr releases search --series-id 12\n  sonarr releases search --series-id 12 --season 3\n  sonarr releases search --series-id 12 --episode-id 345"
        }
        "commands run" => {
            "Examples:\n  sonarr commands run Backup\n  sonarr commands run DownloadedEpisodesScan --body '{\"path\":\"/downloads/show\"}'"
        }
        "settings update" => {
            "Examples:\n  sonarr -o json settings get naming > naming.json\n  sonarr settings update naming naming.json\n  sonarr -o json settings get indexer | jq '.rssSyncInterval = 30' | sonarr settings update indexer -"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every leaf path below `command`.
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

    fn sorted_leaves(command: &clap::Command) -> Vec<String> {
        let mut found = Vec::new();
        leaves(command, "", &mut found);
        found.sort();
        found
    }

    #[test]
    fn every_command_with_arguments_is_in_the_tree_and_no_other() {
        let arguments = Command::augment_subcommands(clap::Command::new("sonarr"));
        assert_eq!(sorted_leaves(&command()), sorted_leaves(&arguments));
    }

    #[test]
    fn a_leaf_takes_its_arguments_and_its_help_from_the_catalogue() {
        let tree = command();
        let delete = find(&tree, &["series", "delete"]).unwrap();
        let about = delete.get_about().map(ToString::to_string);
        assert_eq!(about.as_deref(), Some("Delete a series"));
        let args = delete
            .get_arguments()
            .map(|arg| arg.get_id().as_str())
            .collect::<Vec<_>>();
        assert_eq!(args, ["id", "delete_files", "add_import_list_exclusion"]);
    }

    #[test]
    fn a_shortcut_runs_the_operation_it_names() {
        let tree = command();
        let status = tree.find_subcommand("status").unwrap();
        let about = status.get_about().map(ToString::to_string);
        assert_eq!(
            about.as_deref(),
            Some("Show server version and runtime info (shortcut for `system status`)")
        );
        assert_eq!(
            operation("status").map(|found| found.policy),
            Some(Policy::READ)
        );
    }

    #[test]
    fn groups_need_a_subcommand() {
        let tree = command();
        for group in tree.get_subcommands().filter(|sub| sub.has_subcommands()) {
            assert!(group.is_subcommand_required_set(), "{}", group.get_name());
        }
    }

    #[test]
    fn the_destructive_policy_comes_from_the_catalogue() {
        let destructive = |path| operation(path).and_then(|found| found.policy.destructive);
        assert_eq!(destructive("series delete"), Some(true));
        assert_eq!(destructive("series list"), Some(false));
        assert_eq!(destructive("tags create"), Some(false));
        assert!(operation("completions").is_none());
        assert!(operation("series").is_none());
    }

    #[test]
    fn the_path_names_every_selected_subcommand() {
        let matches = command()
            .try_get_matches_from(["sonarr", "settings", "get", "naming"])
            .unwrap();
        assert_eq!(path(&matches), "settings get naming");
    }

    #[test]
    fn examples_follow_the_long_help_of_the_main_commands() {
        let tree = command();
        for path in [
            "series list",
            "series get",
            "series add",
            "series delete",
            "queue list",
            "releases search",
            "commands run",
            "settings update",
        ] {
            let words = path.split(' ').collect::<Vec<_>>();
            let command = find(&tree, &words).unwrap();
            let help = command.get_after_long_help().map(ToString::to_string);
            assert!(
                help.is_some_and(|help| help.starts_with("Examples:")),
                "{path}"
            );
        }
    }
}

//! How each adapter presents an operation.

#[cfg(any(feature = "cli", feature = "mcp"))]
use crate::Text;

/// Where an operation appears in the CLI's command tree.
#[cfg(feature = "cli")]
#[derive(Clone, Copy, Debug)]
pub struct CliFace {
    /// Top-level command the operation sits under.
    pub group: &'static str,
    /// Subcommand path below the group, words separated by spaces, such as
    /// `manual list`. Never empty: a group only groups.
    pub name: &'static str,
    /// A top-level command that runs the same operation, such as `status`.
    pub shortcut: Option<&'static str>,
    /// One-line help.
    pub about: Text,
    /// Help shown by `--help`, when it says more than `about`.
    pub long_about: Option<&'static str>,
    /// Explicit position in the group's command list; otherwise the
    /// operation's position in [`visit`](crate::visit) decides.
    pub display_order: Option<usize>,
}

#[cfg(feature = "cli")]
impl CliFace {
    /// The full command path, such as `manual-import list`.
    #[must_use]
    pub fn path(&self) -> String {
        format!("{} {}", self.group, self.name)
    }

    /// The leaf command, named by the last word of the path, with its help.
    #[must_use]
    pub fn command(&self) -> clap::Command {
        let leaf = self.name.rsplit(' ').next().unwrap_or(self.name);
        let command = clap::Command::new(leaf).about(self.about.get());
        let command = match self.long_about {
            Some(long_about) => command.long_about(long_about),
            None => command,
        };
        match self.display_order {
            Some(order) => command.display_order(order),
            None => command,
        }
    }
}

/// How an operation appears as an MCP tool.
#[cfg(feature = "mcp")]
#[derive(Clone, Copy, Debug)]
pub struct McpFace {
    /// Tool name.
    pub name: &'static str,
    /// Human-readable title.
    pub title: &'static str,
    /// Tool description.
    pub description: Text,
}

/// Which adapters expose an operation, and as what.
///
/// Each face exists only with its adapter's feature, so a build without
/// `cli` or `mcp` carries no adapter metadata.
#[derive(Clone, Copy, Debug)]
pub struct Adapters {
    /// The CLI command, when the CLI exposes the operation.
    #[cfg(feature = "cli")]
    pub cli: Option<CliFace>,
    /// The MCP tool, when the MCP server exposes the operation.
    #[cfg(feature = "mcp")]
    pub mcp: Option<McpFace>,
}

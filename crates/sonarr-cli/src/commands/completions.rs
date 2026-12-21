//! `sonarr completions`: generate a static shell completion script.

use clap::{Command, ValueEnum};
use clap_complete::{Shell, generate};
use clap_complete_nushell::Nushell;

use crate::output::Outcome;

/// Shells a static completion script can be generated for.
///
/// Extends `clap_complete`'s built-in [`Shell`] set with Nushell (via
/// `clap_complete_nushell`), which `clap_complete` does not ship.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    Nushell,
    #[value(name = "powershell")]
    PowerShell,
    Zsh,
}

/// Generates a static shell completion script for `cmd`.
///
/// Static completion scripts need no config or API client, so this can run
/// before any client is built.
pub(crate) fn run(shell: CompletionShell, mut cmd: Command) -> Outcome<'static> {
    let name = cmd.get_name().to_string();
    let mut bytes = Vec::new();
    match shell {
        CompletionShell::Bash => generate(Shell::Bash, &mut cmd, name, &mut bytes),
        CompletionShell::Elvish => generate(Shell::Elvish, &mut cmd, name, &mut bytes),
        CompletionShell::Fish => generate(Shell::Fish, &mut cmd, name, &mut bytes),
        CompletionShell::PowerShell => generate(Shell::PowerShell, &mut cmd, name, &mut bytes),
        CompletionShell::Zsh => generate(Shell::Zsh, &mut cmd, name, &mut bytes),
        CompletionShell::Nushell => generate(Nushell, &mut cmd, name, &mut bytes),
    }
    Outcome::Bytes(bytes)
}

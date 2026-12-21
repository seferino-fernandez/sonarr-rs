//! The `sonarr` binary.

use sonarr_cli::Terminal;
use std::{io, process::ExitCode};

fn main() -> ExitCode {
    // Answers a shell's completion request and exits; a no-op otherwise.
    clap_complete::CompleteEnv::with_factory(sonarr_cli::command).complete();
    sonarr_cli::run(
        std::env::args_os(),
        &mut Terminal(io::stdout().lock()),
        &mut Terminal(io::stderr().lock()),
        &mut Terminal(io::stdin().lock()),
    )
}

//! Destructive operations ask first, and refuse to run unattended without `--yes`.

use std::process::ExitCode;

use serde_json::json;
use sonarr_core::Method;

use crate::common::memory;
use crate::common::{Stdin, run};

#[test]
fn without_a_terminal_or_yes_a_delete_is_refused_before_any_request() {
    let memory = memory();
    let run = run(
        &memory,
        &["sonarr", "series", "delete", "1"],
        &mut Stdin::piped(""),
    );
    assert_eq!(run.code, ExitCode::from(2), "{}", run.err);
    assert_eq!(run.out, "");
    assert!(run.err.contains("--yes"), "{}", run.err);
    assert_eq!(memory.requests(), []);
}

#[test]
fn yes_sends_the_delete() {
    for yes in ["--yes", "-y"] {
        let memory = memory();
        memory.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
        let run = run(
            &memory,
            &["sonarr", yes, "series", "delete", "1"],
            &mut Stdin::piped(""),
        );
        assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
        let [request] = memory.requests().try_into().unwrap();
        assert_eq!(request.method, Method::DELETE);
        assert_eq!(request.path, "/api/v3/series/1");
    }
}

#[test]
fn yes_is_accepted_after_the_subcommand() {
    let memory = memory();
    memory.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
    let run = run(
        &memory,
        &["sonarr", "series", "delete", "1", "--yes"],
        &mut Stdin::piped(""),
    );
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert_eq!(memory.requests().len(), 1);
}

#[test]
fn a_terminal_answering_no_sends_nothing() {
    for answer in ["n\n", "\n", "nope\n", ""] {
        let memory = memory();
        let run = run(
            &memory,
            &["sonarr", "series", "delete", "1"],
            &mut Stdin::terminal(answer),
        );
        assert_eq!(run.code, ExitCode::from(2), "{answer:?}: {}", run.err);
        assert!(run.err.contains("[y/N]"), "{}", run.err);
        assert_eq!(memory.requests(), [], "{answer:?}");
    }
}

#[test]
fn a_terminal_answering_yes_sends_the_delete() {
    for answer in ["y\n", "YES\n", " y \n"] {
        let memory = memory();
        memory.respond(Method::DELETE, "/api/v3/series/{id}", 200, json!({}));
        let run = run(
            &memory,
            &["sonarr", "series", "delete", "1"],
            &mut Stdin::terminal(answer),
        );
        assert_eq!(run.code, ExitCode::SUCCESS, "{answer:?}: {}", run.err);
        assert!(run.err.contains("[y/N]"), "{}", run.err);
        assert_eq!(memory.requests().len(), 1, "{answer:?}");
    }
}

#[test]
fn a_read_never_asks() {
    let memory = memory();
    memory.respond(Method::GET, "/api/v3/tag", 200, json!([]));
    let run = run(
        &memory,
        &["sonarr", "tags", "list"],
        &mut Stdin::terminal(""),
    );
    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert_eq!(run.err, "");
}

#[test]
fn every_destructive_operation_is_refused_without_yes() {
    for argv in [
        &["sonarr", "system", "restart"][..],
        &["sonarr", "system", "shutdown"],
        &["sonarr", "queue", "delete", "5"],
        &["sonarr", "indexers", "delete", "3"],
        &["sonarr", "backups", "restore", "4"],
        &["sonarr", "episode-files", "delete", "9"],
        &["sonarr", "series", "bulk-delete", "--ids", "1,2"],
    ] {
        let memory = memory();
        let run = run(&memory, argv, &mut Stdin::piped(""));
        assert_eq!(run.code, ExitCode::from(2), "{argv:?}: {}", run.err);
        assert_eq!(memory.requests(), [], "{argv:?}");
    }
}

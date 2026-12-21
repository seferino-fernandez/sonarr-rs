//! Running `sonarr` in-process against an in-memory Sonarr.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::rc::Rc;

use predicates::Predicate;
use predicates::prelude::PredicateBooleanExt;
use predicates::prelude::PredicateBoxExt;
use predicates::str::contains;
use serde_json::json;
use sonarr_cli::Stdio;
use sonarr_core::SonarrClient;
use sonarr_core::env::MapEnv;
use sonarr_core::testing::{InMemory, Recorded, RecordedBody};

/// The config file every run names, which does not exist, so no run reads
/// the developer's configuration.
pub(crate) const MISSING_CONFIG: &str = "/nonexistent/sonarr-cli-test-config.toml";

/// What a run wrote and returned.
pub(crate) struct Run {
    pub(crate) code: ExitCode,
    pub(crate) out: String,
    pub(crate) err: String,
}

/// Standard input that reads `text` and reports whether it is a terminal.
pub(crate) struct Stdin<'a> {
    text: &'a [u8],
    terminal: bool,
}

impl<'a> Stdin<'a> {
    /// A pipe or file holding `text`.
    pub(crate) fn piped(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            terminal: false,
        }
    }

    /// A terminal where the user types `text`.
    pub(crate) fn terminal(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            terminal: true,
        }
    }
}

impl Read for Stdin<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.text.read(buffer)
    }
}

impl sonarr_cli::Input for Stdin<'_> {
    fn is_terminal(&self) -> bool {
        self.terminal
    }
}

/// A client answered by `memory`.
#[expect(
    clippy::expect_used,
    reason = "an in-memory client has a valid default base URL and API key"
)]
pub(crate) fn client_for(memory: &InMemory) -> SonarrClient {
    SonarrClient::builder()
        .in_memory(memory.clone())
        .build()
        .expect("an in-memory client builds")
}

/// Runs `argv` against `memory` with `stdin` and an empty environment.
pub(crate) fn run(memory: &InMemory, argv: &[&str], stdin: &mut Stdin<'_>) -> Run {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = sonarr_cli::run_with_client(
        argv,
        &MapEnv::new(),
        client_for(memory),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin,
        },
    );
    Run {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

/// `sonarr --yes`, run in-process with an environment that names only a
/// config file that does not exist. Destructive commands run without
/// asking, as in a script.
pub(crate) fn sonarr() -> Sonarr {
    Sonarr {
        argv: vec!["sonarr".into(), "--yes".into()],
        env: MapEnv::new().with("SONARR_CONFIG", MISSING_CONFIG),
        stdin: String::new(),
        upstream: None,
    }
}

/// A `sonarr` run being set up.
#[must_use]
pub(crate) struct Sonarr {
    argv: Vec<OsString>,
    env: MapEnv,
    stdin: String,
    upstream: Option<InMemory>,
}

impl Sonarr {
    /// Appends `arg` to the command line.
    pub(crate) fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.argv.push(arg.into());
        self
    }

    /// Appends `args` to the command line.
    pub(crate) fn args<I>(mut self, args: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.argv.extend(args.into_iter().map(Into::into));
        self
    }

    /// Sets the environment variable `key` to `value`.
    pub(crate) fn env(mut self, key: &str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        self.env = self
            .env
            .with(key, value.as_ref().to_string_lossy().into_owned());
        self
    }

    /// Pipes `text` to standard input.
    pub(crate) fn write_stdin(mut self, text: impl Into<String>) -> Self {
        self.stdin = text.into();
        self
    }

    /// Sends every request to `memory` instead of a client built from
    /// configuration.
    pub(crate) fn against(mut self, memory: &InMemory) -> Self {
        self.upstream = Some(memory.clone());
        self
    }

    /// Runs the command, writing standard output to `out` and standard
    /// error to `err`, and returns its exit code.
    pub(crate) fn run_into(
        self,
        out: &mut impl sonarr_cli::Output,
        err: &mut impl sonarr_cli::Output,
    ) -> ExitCode {
        let mut stdin = Stdin::piped(&self.stdin);
        match self.upstream {
            Some(memory) => sonarr_cli::run_with_client(
                self.argv,
                &self.env,
                client_for(&memory),
                Stdio {
                    out,
                    err,
                    stdin: &mut stdin,
                },
            ),
            None => sonarr_cli::run_with_env(self.argv, &self.env, out, err, &mut stdin),
        }
    }

    /// Runs the command and returns what it wrote.
    pub(crate) fn output(self) -> Run {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = self.run_into(&mut out, &mut err);
        Run {
            code,
            out: String::from_utf8_lossy(&out).into_owned(),
            err: String::from_utf8_lossy(&err).into_owned(),
        }
    }

    /// Runs the command and writes both streams, in order, into one text.
    pub(crate) fn combined(self) -> (ExitCode, String) {
        let shared = Shared::default();
        let code = self.run_into(&mut shared.clone(), &mut shared.clone());
        let text = String::from_utf8_lossy(&shared.0.borrow()).into_owned();
        (code, text)
    }

    /// Runs the command for assertions on its result.
    pub(crate) fn assert(self) -> Assert {
        Assert(self.output())
    }
}

/// A stream both standard output and standard error write to.
#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl sonarr_cli::Output for Shared {}

/// A stream whose every write fails with `.0`.
pub(crate) struct Failing(pub(crate) io::ErrorKind);

impl sonarr_cli::Output for Failing {}

impl Write for Failing {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(self.0))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::from(self.0))
    }
}

/// A mock HTTP server, for the tests that check what a client built from
/// configuration sends, and the runtime serving it in the background
/// while a test runs `sonarr` in-process. Keep the runtime alive as long as
/// the server.
#[expect(clippy::expect_used, reason = "a test cannot run without its runtime")]
pub(crate) fn mock_server() -> (tokio::runtime::Runtime, wiremock::MockServer) {
    let runtime = tokio::runtime::Runtime::new().expect("a test runtime starts");
    let server = runtime.block_on(wiremock::MockServer::start());
    (runtime, server)
}

/// The result of a finished run, asserted on in a chain.
pub(crate) struct Assert(Run);

impl Assert {
    /// Asserts the run exited 0.
    pub(crate) fn success(self) -> Self {
        assert_eq!(
            self.0.code,
            ExitCode::SUCCESS,
            "stdout: {}\nstderr: {}",
            self.0.out,
            self.0.err
        );
        self
    }

    /// Asserts the run did not exit 0.
    pub(crate) fn failure(self) -> Self {
        assert_ne!(
            self.0.code,
            ExitCode::SUCCESS,
            "stdout: {}\nstderr: {}",
            self.0.out,
            self.0.err
        );
        self
    }

    /// Asserts the run exited `code`.
    pub(crate) fn code(self, code: u8) -> Self {
        assert_eq!(
            self.0.code,
            ExitCode::from(code),
            "stdout: {}\nstderr: {}",
            self.0.out,
            self.0.err
        );
        self
    }

    /// Asserts standard output satisfies `expected`.
    pub(crate) fn stdout(self, expected: impl Predicate<str> + Send + Sync + 'static) -> Self {
        let expected = expected.boxed();
        assert!(
            expected.eval(&self.0.out),
            "stdout fails {expected}:\n{}\nstderr: {}",
            self.0.out,
            self.0.err
        );
        self
    }

    /// Asserts standard error satisfies `expected`.
    pub(crate) fn stderr(self, expected: impl Predicate<str> + Send + Sync + 'static) -> Self {
        let expected = expected.boxed();
        assert!(
            expected.eval(&self.0.err),
            "stderr fails {expected}:\n{}\nstdout: {}",
            self.0.err,
            self.0.out
        );
        self
    }

    /// What the run wrote and returned.
    pub(crate) fn get_output(&self) -> &Run {
        &self.0
    }
}

/// Each request `memory` received, as `METHOD path`, oldest first.
pub(crate) fn sent(memory: &InMemory) -> Vec<String> {
    memory
        .requests()
        .into_iter()
        .map(|request| format!("{} {}", request.method, request.path))
        .collect()
}

/// The one request `memory` received.
#[expect(
    clippy::panic,
    reason = "a test helper fails its test when the count is not one"
)]
pub(crate) fn only_request(memory: &InMemory) -> Recorded {
    let requests = memory.requests();
    let [request] = requests.as_slice() else {
        panic!("expected one request, got {requests:#?}");
    };
    request.clone()
}

/// The JSON body of `request`.
#[expect(
    clippy::panic,
    reason = "a test helper fails its test when the body is not JSON"
)]
pub(crate) fn json_body(request: &Recorded) -> &serde_json::Value {
    let RecordedBody::Json(body) = &request.body else {
        panic!("expected a JSON body, got {:?}", request.body);
    };
    body
}

/// The fixture `name`, such as `statistics`, recorded for API `version`
/// (`v3` or `v5`).
#[expect(
    clippy::expect_used,
    reason = "a missing or malformed fixture fails the test that reads it"
)]
pub(crate) fn fixture(version: &str, name: &str) -> serde_json::Value {
    let path = format!(
        "{}/../sonarr-core/tests/fixtures/{version}/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("the fixture exists");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// A secret no rendered notification output may contain.
pub(crate) const NOTIFICATION_SECRET: &str = "notification-secret-marker-7f3a";

/// A notification whose `apiKey`-privacy field holds [`NOTIFICATION_SECRET`].
pub(crate) fn notification_with_secret() -> serde_json::Value {
    json!({
        "id": 4,
        "name": "Pushover",
        "implementation": "Pushover",
        "configContract": "PushoverSettings",
        "fields": [
            {"order": 0, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": NOTIFICATION_SECRET},
            {"order": 1, "name": "userKey", "label": "User Key", "privacy": "normal", "value": "visible-user-key"}
        ]
    })
}

/// A secret no rendered import-list output may contain.
pub(crate) const IMPORT_LIST_SECRET: &str = "import-list-secret-marker-5c1e";

/// An import list whose `apiKey`-privacy field holds [`IMPORT_LIST_SECRET`].
pub(crate) fn import_list_with_secret() -> serde_json::Value {
    json!({
        "id": 3,
        "name": "Trakt Watchlist",
        "implementation": "TraktUserImport",
        "configContract": "TraktUserSettings",
        "listType": "trakt",
        "fields": [
            {"order": 0, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": IMPORT_LIST_SECRET},
            {"order": 1, "name": "authUser", "label": "Auth User", "privacy": "userName", "value": "masked-auth-user"},
            {"order": 2, "name": "listName", "label": "List Name", "privacy": "normal", "value": "visible-list-name"}
        ]
    })
}

/// A secret no rendered indexer output may contain.
pub(crate) const INDEXER_SECRET: &str = "indexer-secret-marker-2b9d";

/// An indexer whose `apiKey`-privacy field holds [`INDEXER_SECRET`].
pub(crate) fn indexer_with_secret() -> serde_json::Value {
    json!({
        "id": 7,
        "name": "Nzbgeek",
        "implementation": "Newznab",
        "configContract": "NewznabSettings",
        "protocol": "usenet",
        "priority": 25,
        "enableRss": true,
        "fields": [
            {"order": 0, "name": "baseUrl", "label": "URL", "privacy": "normal", "value": "https://api.nzbgeek.example"},
            {"order": 1, "name": "apiKey", "label": "API Key", "privacy": "apiKey", "value": INDEXER_SECRET}
        ]
    })
}

/// Runs `sonarr` against `memory` with `args`, expects success, and returns
/// its stdout.
pub(crate) fn run_against(memory: &InMemory, args: &[&str]) -> String {
    sonarr()
        .against(memory)
        .args(args)
        .assert()
        .success()
        .get_output()
        .out
        .clone()
}

/// Runs `sonarr` with `args` and no configuration, asserting a clap usage
/// error (exit 2, clap's `--help` hint) mentioning `expected` that never
/// reached configuration.
pub(crate) fn assert_usage_error_before_configuration_access(args: &[&str], expected: &str) {
    sonarr().args(args).assert().code(2).stderr(
        contains(expected)
            .and(contains("For more information, try '--help'."))
            .and(contains("no API key configured").not()),
    );
}

/// An in-memory transport for CLI tests.
pub(crate) fn memory() -> InMemory {
    InMemory::new()
}

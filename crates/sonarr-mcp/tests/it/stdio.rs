//! The real `sonarr-mcp` binary, spoken to over stdio by a JSON-RPC client
//! with Sonarr served over HTTP.

#![expect(
    clippy::indexing_slicing,
    reason = "indexing a serde_json::Value by key or position yields Null when absent and never panics"
)]

use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::common::{API_KEY, binary_path};

/// How long a reply may take before the smoke test gives up on the server.
const REPLY_TIMEOUT: Duration = Duration::from_secs(30);

/// A running server, killed when dropped.
struct Server {
    // Held so the child is killed on drop.
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Server {
    /// Starts the binary with only the Sonarr connection variables and,
    /// under coverage, the profile file in its environment.
    #[expect(
        clippy::expect_used,
        reason = "a binary that cannot start or has no pipes fails the smoke test"
    )]
    fn start(sonarr: &MockServer) -> Self {
        let mut command = tokio::process::Command::new(binary_path());
        command
            .env_clear()
            .env("SONARR_CONFIG", "/nonexistent/sonarr-mcp-test-config.toml")
            .env("SONARR_BASE_URL", sonarr.uri())
            .env("SONARR_API_KEY", API_KEY)
            .env("RUST_LOG", "off")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        let mut child = command.spawn().expect("sonarr-mcp starts");
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        Self {
            _child: child,
            stdin,
            lines: BufReader::new(stdout).lines(),
        }
    }

    /// Writes `message` as one line.
    #[expect(
        clippy::expect_used,
        reason = "a server that stops reading fails the smoke test"
    )]
    async fn send(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .await
            .expect("the server reads its stdin");
    }

    /// Sends the request `method` with `params` as `id` and returns the
    /// reply carrying that id.
    #[expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a silent, closed or garbled server fails the smoke test"
    )]
    async fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let line = tokio::time::timeout(REPLY_TIMEOUT, self.lines.next_line())
                .await
                .unwrap_or_else(|_| panic!("no reply to {method}"))
                .expect("stdout reads")
                .unwrap_or_else(|| panic!("the server exited before answering {method}"));
            let reply: Value = serde_json::from_str(&line).expect("each stdout line is JSON");
            if reply["id"] == id {
                return reply;
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_binary_lists_its_tools_and_calls_one_over_stdio() {
    let sonarr = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/status"))
        .and(header("X-Api-Key", API_KEY))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"appName": "Sonarr", "version": "4.0.0.0"})),
        )
        .expect(1)
        .mount(&sonarr)
        .await;
    let mut server = Server::start(&sonarr);

    let initialized = server
        .request(
            0,
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "smoke", "version": "1"},
            }),
        )
        .await;
    assert_eq!(
        initialized["result"]["serverInfo"]["name"], "sonarr-mcp",
        "{initialized}"
    );
    server
        .send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .await;

    let listed = server.request(1, "tools/list", json!({})).await;
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .map_or_default(|tools| {
            tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect()
        });
    assert!(names.contains(&"sonarr_get_system_status"), "{listed}");

    let called = server
        .request(
            2,
            "tools/call",
            json!({"name": "sonarr_get_system_status", "arguments": {}}),
        )
        .await;
    assert_eq!(called["result"]["isError"], false, "{called}");
    assert_eq!(
        called["result"]["structuredContent"]["version"], "4.0.0.0",
        "{called}"
    );
}

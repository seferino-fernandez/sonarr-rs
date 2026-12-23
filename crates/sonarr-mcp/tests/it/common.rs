//! An MCP client talking JSON-RPC to the real handler over an in-memory
//! pipe, the way a stdio client does, with Sonarr answered by an
//! [`InMemory`].

#![expect(
    clippy::indexing_slicing,
    reason = "indexing a serde_json::Value by key or position yields Null when absent and never panics"
)]

use rmcp::ServiceExt;
use serde_json::{Value, json};
use sonarr_core::testing::InMemory;
use sonarr_core::{SecretString, SonarrClient};
use sonarr_mcp::{AppTools, ConfirmDestructive, McpConfig};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};

/// The API key every test client sends, and so the one redaction masks.
pub(crate) const API_KEY: &str = "test-key";

/// The first protocol version whose requests carry their own client
/// capabilities, and so the first a server can ask to confirm.
pub(crate) const V_MODERN: &str = "2026-07-28";

/// An argument no tool declares.
pub(crate) const SENTINEL: &str = "SENTINEL";

/// What the client says it can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Client {
    /// A 2026-07-28 client that declares form elicitation, so it can
    /// confirm a destructive call.
    Eliciting,
    /// A 2026-07-28 client that declares no elicitation.
    Plain,
}

impl Client {
    /// Both kinds of client.
    pub(crate) const ALL: [Self; 2] = [Self::Eliciting, Self::Plain];

    /// The capabilities the client declares on every request.
    fn capabilities(self) -> Value {
        match self {
            Self::Eliciting => json!({"elicitation": {"form": {}}}),
            Self::Plain => json!({}),
        }
    }
}

/// The default settings with `read_only`.
pub(crate) fn read_only() -> McpConfig {
    let mut settings = McpConfig::default();
    settings.read_only = true;
    settings
}

/// The default settings with the confirmation policy `policy`.
pub(crate) fn confirming(policy: ConfirmDestructive) -> McpConfig {
    let mut settings = McpConfig::default();
    settings.confirm_destructive = policy;
    settings
}

/// A client answered by `upstream`, with API key [`API_KEY`].
#[expect(
    clippy::expect_used,
    reason = "an in-memory client with an API key always builds"
)]
pub(crate) fn client_over(upstream: &InMemory) -> SonarrClient {
    SonarrClient::builder()
        .in_memory(upstream.clone())
        .api_key(SecretString::from(API_KEY))
        .build()
        .expect("an in-memory client builds")
}

/// The `sonarr-mcp` binary Cargo built for these tests.
pub(crate) fn binary_path() -> &'static str {
    env!("CARGO_BIN_EXE_sonarr-mcp")
}

/// The `sonarr-mcp` binary with an environment that names only a config
/// file that does not exist and, under coverage, the profile file the run
/// writes to.
pub(crate) fn binary() -> assert_cmd::Command {
    let mut command = assert_cmd::Command::new(binary_path());
    command
        .env_clear()
        .env("SONARR_CONFIG", "/nonexistent/sonarr-mcp-test-config.toml");
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// One client connection to a served handler, with the Sonarr it calls.
pub(crate) struct Mcp {
    upstream: InMemory,
    client: Client,
    writer: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
}

impl Mcp {
    /// A connection to a handler with the default settings, answered by
    /// `upstream`, from an eliciting client.
    pub(crate) fn over(upstream: &InMemory) -> Self {
        Self::open(upstream, McpConfig::default(), Client::Eliciting)
    }

    /// A connection to a handler with `settings`, answered by `upstream`,
    /// from `client`. The server task ends when the connection drops.
    pub(crate) fn open(upstream: &InMemory, settings: McpConfig, client: Client) -> Self {
        let tools = AppTools::new(client_over(upstream), settings);
        let (client_end, server_end) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            // A failed handshake shows up in the test as a closed pipe.
            if let Ok(running) = tools.serve(server_end).await {
                drop(running.waiting().await);
            }
        });
        let (reader, writer) = tokio::io::split(client_end);
        Self {
            upstream: upstream.clone(),
            client,
            writer,
            lines: BufReader::new(reader).lines(),
            next_id: 1,
        }
    }

    /// Sends the JSON-RPC request `method` with `params`, carrying the
    /// client's protocol version and capabilities, and returns the whole
    /// response with its id.
    #[expect(
        clippy::expect_used,
        reason = "the line was parsed as JSON before it was returned"
    )]
    pub(crate) async fn request(&mut self, method: &str, params: Value) -> Value {
        let line = self.request_line(method, params).await;
        serde_json::from_str(&line).expect("the server writes JSON")
    }

    /// [`Mcp::request`], returning the response line exactly as the
    /// server wrote it.
    #[expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a closed or garbled pipe fails the test that reads it"
    )]
    pub(crate) async fn request_line(&mut self, method: &str, mut params: Value) -> String {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        if let Some(object) = params.as_object_mut() {
            object.insert(
                "_meta".to_owned(),
                json!({
                    "io.modelcontextprotocol/protocolVersion": V_MODERN,
                    "io.modelcontextprotocol/clientInfo": {"name": "it", "version": "0"},
                    "io.modelcontextprotocol/clientCapabilities": self.client.capabilities(),
                }),
            );
        }
        let mut request =
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        request.push('\n');
        self.writer
            .write_all(request.as_bytes())
            .await
            .expect("the server reads");
        loop {
            let line = self
                .lines
                .next_line()
                .await
                .expect("the pipe reads")
                .unwrap_or_else(|| panic!("the server closed before answering {method}"));
            let message: Value = serde_json::from_str(&line).expect("the server writes JSON");
            if message["id"] == id {
                return line;
            }
        }
    }

    /// The `result` of `method` with `params`, which must not be a
    /// JSON-RPC error.
    pub(crate) async fn result(&mut self, method: &str, params: Value) -> Value {
        let response = self.request(method, params).await;
        assert!(response.get("error").is_none(), "{response}");
        response["result"].clone()
    }

    /// The tools `tools/list` returns.
    #[expect(
        clippy::expect_used,
        reason = "tools/list always answers a tools array"
    )]
    pub(crate) async fn tools(&mut self) -> Vec<Value> {
        self.result("tools/list", json!({}))
            .await
            .get("tools")
            .and_then(Value::as_array)
            .expect("tools/list answers a tools array")
            .clone()
    }

    /// The names of the tools `tools/list` returns, in order.
    pub(crate) async fn tool_names(&mut self) -> Vec<String> {
        self.tools()
            .await
            .iter()
            .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
            .collect()
    }

    /// The result of calling `name` with `arguments`.
    pub(crate) async fn call(&mut self, name: &str, arguments: Value) -> Call {
        Call(
            self.result("tools/call", json!({"name": name, "arguments": arguments}))
                .await,
        )
    }

    /// The result of retrying the call of `name` with `arguments`, carrying
    /// the sealed `state` and the client's confirmation `answer`.
    pub(crate) async fn answer(
        &mut self,
        name: &str,
        arguments: Value,
        state: &str,
        answer: Value,
    ) -> Call {
        Call(
            self.result(
                "tools/call",
                json!({
                    "name": name,
                    "arguments": arguments,
                    "requestState": state,
                    "inputResponses": {"confirm": answer},
                }),
            )
            .await,
        )
    }

    /// Each request Sonarr received, as `METHOD path`, oldest first.
    pub(crate) fn sent(&self) -> Vec<String> {
        sent(&self.upstream)
    }
}

/// Each request `upstream` received, as `METHOD path`, oldest first.
pub(crate) fn sent(upstream: &InMemory) -> Vec<String> {
    upstream
        .requests()
        .into_iter()
        .map(|recorded| format!("{} {}", recorded.method, recorded.path))
        .collect()
}

/// The accepting answer to a confirmation.
pub(crate) fn accept() -> Value {
    json!({"action": "accept", "content": {"confirm": true}})
}

/// The declining answer to a confirmation.
pub(crate) fn decline() -> Value {
    json!({"action": "decline"})
}

/// How a legacy MCP client responds when the server sends `elicitation/create`.
#[derive(Clone, Debug)]
pub(crate) enum LegacyReply {
    /// Respond with a JSON-RPC result (an [`rmcp::model::ElicitResult`] JSON object).
    Result(Value),
    /// Respond with a JSON-RPC error.
    Error { code: i32, message: &'static str },
    /// Never reply and advance paused Tokio time past the 300-second timeout.
    Timeout,
}

/// A legacy (`2025-06-18` / `2025-11-25` / `2024-11-05`) MCP session that
/// negotiates via `initialize` + `notifications/initialized` and can answer
/// server-initiated `elicitation/create` requests.
pub(crate) struct LegacyMcp {
    upstream: InMemory,
    writer: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
}

impl LegacyMcp {
    /// Opens a legacy session with `protocol_version` and `capabilities`.
    pub(crate) async fn open(
        upstream: &InMemory,
        settings: McpConfig,
        protocol_version: &str,
        capabilities: Value,
    ) -> Self {
        let tools = AppTools::new(client_over(upstream), settings);
        let (client_end, server_end) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            if let Ok(running) = tools.serve(server_end).await {
                drop(running.waiting().await);
            }
        });
        let (reader, writer) = tokio::io::split(client_end);
        let mut session = Self {
            upstream: upstream.clone(),
            writer,
            lines: BufReader::new(reader).lines(),
            next_id: 1,
        };
        let init_id = session.next_id;
        session.next_id = session.next_id.saturating_add(1);
        session
            .send(&json!({
                "jsonrpc": "2.0",
                "id": init_id,
                "method": "initialize",
                "params": {
                    "protocolVersion": protocol_version,
                    "capabilities": capabilities,
                    "clientInfo": {"name": "legacy-it", "version": "0"},
                },
            }))
            .await;
        let init_response = session.read_json().await;
        assert_eq!(init_response["id"], init_id, "{init_response}");
        assert!(init_response.get("error").is_none(), "{init_response}");
        session
            .send(&json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized",
            }))
            .await;
        session
    }

    #[expect(clippy::expect_used, reason = "pipe write failure fails the test")]
    async fn send(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("the server reads");
    }

    #[expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a closed or garbled pipe fails the test"
    )]
    async fn read_json(&mut self) -> Value {
        let line = self
            .lines
            .next_line()
            .await
            .expect("the pipe reads")
            .unwrap_or_else(|| panic!("the server closed before answering"));
        serde_json::from_str(&line).expect("the server writes JSON")
    }

    /// Calls `name` with `arguments`, answering any server-initiated
    /// `elicitation/create` request using `reply`, and returns the call result
    /// plus the elicitation params if one was sent.
    pub(crate) async fn call(
        &mut self,
        name: &str,
        arguments: Value,
        reply: LegacyReply,
    ) -> (Call, Option<Value>) {
        let call_id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": call_id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        }))
        .await;
        let mut elicited = None;
        loop {
            let message = self.read_json().await;
            if message["method"] == "elicitation/create" {
                let req_id = message["id"].clone();
                elicited = Some(message["params"].clone());
                assert_eq!(self.sent(), Vec::<String>::new(), "asking sends nothing");
                match &reply {
                    LegacyReply::Result(result) => {
                        self.send(&json!({
                            "jsonrpc": "2.0",
                            "id": req_id,
                            "result": result,
                        }))
                        .await;
                    }
                    LegacyReply::Error {
                        code,
                        message: error_message,
                    } => {
                        self.send(&json!({
                            "jsonrpc": "2.0",
                            "id": req_id,
                            "error": {"code": code, "message": error_message},
                        }))
                        .await;
                    }
                    LegacyReply::Timeout => {
                        tokio::time::advance(std::time::Duration::from_secs(301)).await;
                    }
                }
                continue;
            }
            if message["id"] == call_id {
                assert!(message.get("error").is_none(), "{message}");
                return (Call(message["result"].clone()), elicited);
            }
        }
    }

    /// Calls `name` with `arguments`, cancels the call once the server asks to
    /// confirm it, then answers the leftover prompt with `answer`.
    pub(crate) async fn cancel_then_answer(&mut self, name: &str, arguments: Value, answer: Value) {
        let call_id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": call_id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        }))
        .await;
        let prompt = self.read_json().await;
        assert_eq!(prompt["method"], "elicitation/create", "{prompt}");
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/cancelled",
            "params": {"requestId": call_id, "reason": "the user stopped"},
        }))
        .await;
        self.send(&json!({"jsonrpc": "2.0", "id": prompt["id"], "result": answer}))
            .await;
    }

    /// Each request Sonarr received, as `METHOD path`, oldest first.
    pub(crate) fn sent(&self) -> Vec<String> {
        sent(&self.upstream)
    }
}

/// A `tools/call` result as the client received it.
#[derive(Debug)]
pub(crate) struct Call(pub(crate) Value);

impl Call {
    /// Whether the call completed (rather than asking for input).
    pub(crate) fn is_complete(&self) -> bool {
        self.0["resultType"] == "complete" || self.0.get("resultType").is_none()
    }

    /// Whether the result is flagged `isError`.
    pub(crate) fn is_error(&self) -> bool {
        self.0["isError"] == true
    }

    /// Asserts the call completed without a tool error.
    pub(crate) fn assert_ok(&self) {
        assert!(self.is_complete() && !self.is_error(), "{}", self.0);
    }

    /// The text of a completed tool error.
    #[expect(clippy::expect_used, reason = "a tool error always has one text block")]
    pub(crate) fn error_text(&self) -> &str {
        assert!(self.is_complete() && self.is_error(), "{}", self.0);
        self.0["content"][0]["text"]
            .as_str()
            .expect("a tool error is text")
    }

    /// The sealed state of a confirmation request.
    #[expect(
        clippy::expect_used,
        reason = "a confirmation request always carries its sealed state"
    )]
    pub(crate) fn request_state(&self) -> &str {
        assert_eq!(self.0["resultType"], "input_required", "{}", self.0);
        self.0["requestState"]
            .as_str()
            .expect("a confirmation request carries its state")
    }

    /// The `structuredContent` of the result.
    pub(crate) fn structured(&self) -> &Value {
        &self.0["structuredContent"]
    }
}

/// An in-memory transport for MCP tests.
pub(crate) fn memory() -> InMemory {
    InMemory::new()
}

/// The fixture `name` the client's tests share, recorded for API `version`
/// (`v3` or `v5`).
#[expect(
    clippy::expect_used,
    reason = "a missing or malformed fixture fails the test that reads it"
)]
pub(crate) fn fixture(version: &str, name: &str) -> Value {
    let path = format!(
        "{}/../sonarr-core/tests/fixtures/{version}/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("the fixture exists");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

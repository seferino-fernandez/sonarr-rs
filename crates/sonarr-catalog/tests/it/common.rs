use sonarr_catalog::{Operation, Policy, Spec, Visitor, visit};
use sonarr_core::SonarrClient;
use sonarr_core::testing::InMemory;

/// A client answered by `memory`.
#[expect(
    clippy::expect_used,
    reason = "an in-memory client has a valid base URL and API key"
)]
pub(crate) fn client_for(memory: &InMemory) -> SonarrClient {
    SonarrClient::builder()
        .in_memory(memory.clone())
        .build()
        .expect("an in-memory client builds")
}

/// The `version` fixture `name` shared with the client's tests, such as
/// `fixture("v3", "command_queued")`.
#[expect(
    clippy::expect_used,
    reason = "every fixture name a test passes is a checked-in JSON file"
)]
pub(crate) fn fixture(version: &str, name: &str) -> serde_json::Value {
    let path = format!(
        "{}/../sonarr-core/tests/fixtures/{version}/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("the fixture exists");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// One visited operation's declaration.
pub(crate) struct Entry {
    pub(crate) spec: Spec,
}

impl Entry {
    /// The full CLI path, such as `manual-import list`.
    #[cfg(feature = "cli")]
    pub(crate) fn cli_path(&self) -> Option<String> {
        self.spec
            .adapters
            .cli
            .as_ref()
            .map(sonarr_catalog::CliFace::path)
    }

    /// The MCP tool name.
    #[cfg(feature = "mcp")]
    pub(crate) fn tool(&self) -> Option<&'static str> {
        self.spec.adapters.mcp.as_ref().map(|mcp| mcp.name)
    }

    pub(crate) const fn policy(&self) -> Policy {
        self.spec.policy
    }
}

struct Collect(Vec<Entry>);

impl Visitor for Collect {
    fn operation<O: Operation>(&mut self) {
        self.0.push(Entry { spec: O::SPEC });
    }
}

/// Every operation, in `visit` order.
pub(crate) fn entries() -> Vec<Entry> {
    let mut collect = Collect(Vec::new());
    visit(&mut collect);
    collect.0
}

/// An in-memory transport for catalogue tests.
pub(crate) fn memory() -> InMemory {
    InMemory::new()
}

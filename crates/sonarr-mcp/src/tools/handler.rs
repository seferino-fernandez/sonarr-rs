//! [`AppTools`]: the rmcp tool handler. Owns the API client, the settings and
//! the tool table every call is checked against and run from, built once per
//! handler from the operation catalogue.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;

use rmcp::model::Tool;
use sonarr_core::SonarrClient;

use super::catalogue::{Entry, entries};
use super::confirm::Confirmations;
use crate::config::McpConfig;

/// MCP tool handler for the Sonarr API.
///
/// A cheap handle: cloning it bumps one reference count, so every clone
/// shares the client, the tool table and the spent confirmations.
#[derive(Clone)]
pub struct AppTools(Arc<Inner>);

/// The state every [`AppTools`] handle shares.
pub struct Inner {
    pub(super) client: SonarrClient,
    pub(super) settings: McpConfig,
    /// Every tool, in catalogue order, input schemas closed.
    entries: Vec<Entry>,
    /// The index in `entries` of every tool, by name.
    by_name: HashMap<String, usize>,
    /// The read-only tools, as `tools/list` advertises them in read-only mode.
    read_only_tools: Vec<Tool>,
    /// Seals confirmation requests and remembers the spent ones.
    pub(super) confirmations: Confirmations,
}

impl AppTools {
    /// Builds a handler around an already-constructed client with the MCP
    /// settings `settings`.
    ///
    /// Builds every tool and closes each input schema once, so requests
    /// never rebuild tools or copy schemas.
    ///
    /// # Examples
    ///
    /// Serving the tools over standard input and output:
    ///
    /// ```no_run
    /// use rmcp::ServiceExt;
    /// use sonarr_core::SonarrClient;
    /// use sonarr_mcp::{AppTools, McpConfig};
    ///
    /// # async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = SonarrClient::builder()
    ///     .base_url("http://localhost:8989")
    ///     .api_key("0123456789abcdef0123456789abcdef".into())
    ///     .build()?;
    /// let tools = AppTools::new(client, McpConfig::default());
    /// tools.serve(rmcp::transport::io::stdio()).await?.waiting().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(client: SonarrClient, settings: McpConfig) -> Self {
        let entries = entries();
        let by_name = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.tool.name.to_string(), index))
            .collect();
        let read_only_tools = entries
            .iter()
            .filter(|entry| entry.read_only)
            .map(|entry| entry.tool.clone())
            .collect();
        Self(Arc::new(Inner {
            client,
            settings,
            entries,
            by_name,
            read_only_tools,
            confirmations: Confirmations::new(),
        }))
    }
}

impl Inner {
    /// The entry of the tool `name`, whatever the mode.
    pub(super) fn get(&self, name: &str) -> Option<&Entry> {
        self.by_name
            .get(name)
            .and_then(|index| self.entries.get(*index))
    }

    /// The tools `tools/list` advertises: only the read-only ones when
    /// `read_only` is set.
    pub(super) fn list(&self, read_only: bool) -> Vec<Tool> {
        if read_only {
            self.read_only_tools.clone()
        } else {
            self.entries
                .iter()
                .map(|entry| entry.tool.clone())
                .collect()
        }
    }
}

impl Deref for AppTools {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::AppTools;
    use crate::config::McpConfig;

    fn tools(settings: McpConfig) -> AppTools {
        AppTools::new(crate::tools::test_support::client(), settings)
    }

    #[test]
    fn clones_share_one_state_and_handlers_do_not() {
        let first = tools(McpConfig::default());
        let clone = first.clone();
        assert!(Arc::ptr_eq(&first.0, &clone.0));
        let second = tools(McpConfig::default());
        assert!(!Arc::ptr_eq(&first.0, &second.0));
    }

    #[test]
    fn listing_shares_the_closed_schemas() {
        let tools = tools(McpConfig::default());
        for read_only in [false, true] {
            let listed = tools.list(read_only);
            assert_ne!(listed.len(), 0);
            for tool in listed {
                let entry = tools.get(&tool.name).unwrap();
                assert!(Arc::ptr_eq(&entry.tool.input_schema, &tool.input_schema));
                assert!(!read_only || entry.read_only, "{}", tool.name);
            }
        }
        assert!(tools.list(true).len() < tools.list(false).len());
        assert!(tools.get("unknown_tool").is_none());
    }
}

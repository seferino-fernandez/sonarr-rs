use super::budget::{enforce_response_budget, enforce_write_budget};
use super::confirm::elicit_legacy;
use super::handler::AppTools;
use super::pipeline::Admitted;
use super::types::ToolError;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, Implementation, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, Tool,
};
use rmcp::service::MaybeSendFuture;
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    model::{ListToolsResult, ServerConfig},
    service::RequestContext,
};

/// The server instructions `get_info` serves: the rules every tool shares.
/// Guidance for one tool lives in its description.
const INSTRUCTIONS: &str = include_str!("instructions.md");

/// The answer to a call cancelled while its confirmation was pending.
const CANCELLED: &str = "confirmation_declined: the call was cancelled";

impl ServerHandler for AppTools {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        // Named explicitly rather than inherited from `ProtocolVersion::LATEST`,
        // so an SDK bump cannot change the version this server advertises.
        info.protocol_version = ProtocolVersion::V_2026_07_28;
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
            .with_description(env!("CARGO_PKG_DESCRIPTION"));
        info.instructions = Some(INSTRUCTIONS.to_string());
        info
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, McpError>> + MaybeSendFuture + '_ {
        let tools = self.list(self.settings.read_only);
        std::future::ready(Ok(ListToolsResult::with_all_items(tools)
            .with_ttl_ms(300_000)
            .with_cache_scope(CacheScope::Private)))
    }

    /// Every failure is a tool error the agent can read and act on; only an
    /// unknown tool name is a protocol error.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        tracing::info!(tool = %request.name, "call_tool");
        let Some(entry) = self.get(&request.name) else {
            return Err(McpError::invalid_params("tool not found", None));
        };
        let result = match self.admit(entry, &request, &context) {
            Ok(Admitted::Run(run)) => run.await,
            Ok(Admitted::Confirm(input_required)) => return Ok(input_required.into()),
            Ok(Admitted::ConfirmLegacy(run)) => {
                // rmcp only signals a cancelled request, so without this an
                // answer to the leftover prompt would still run the tool.
                let answer = tokio::select! {
                    biased;
                    () = context.ct.cancelled() => Err(CANCELLED.to_owned()),
                    answer = elicit_legacy(&request.name, &context) => answer,
                };
                if let Err(message) = answer {
                    return Ok(ToolError::from(message).into_result().into());
                }
                run.await
            }
            Err(message) => return Ok(ToolError::from(message).into_result().into()),
        };
        let limit = self.settings.max_response_bytes;
        Ok(if entry.read_only || result.is_error == Some(true) {
            enforce_response_budget(result, limit)
        } else {
            enforce_write_budget(result, limit)
        }
        .into())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        let entry = self.get(name)?;
        if self.settings.read_only && !entry.read_only {
            return None;
        }
        Some(entry.tool.clone())
    }
}

#[cfg(test)]
mod tests {
    use rmcp::ServerHandler;

    use crate::config::McpConfig;
    use crate::tools::handler::AppTools;
    use crate::tools::test_support::client;

    fn tools(read_only: bool) -> AppTools {
        AppTools::new(
            client(),
            McpConfig {
                read_only,
                ..McpConfig::default()
            },
        )
    }

    #[test]
    fn lookup_finds_every_tool_and_read_only_hides_the_writes() {
        let off = tools(false);
        let on = tools(true);
        let all = off.list(false);
        for tool in &all {
            assert_eq!(off.get_tool(&tool.name), Some(tool.clone()));
            let reads = off.get(&tool.name).is_some_and(|entry| entry.read_only);
            assert_eq!(on.get_tool(&tool.name), reads.then(|| tool.clone()));
        }
        assert!(all.iter().any(|tool| on.get_tool(&tool.name).is_none()));
        assert!(off.get_tool("unknown_tool").is_none());
        assert!(on.get_tool("unknown_tool").is_none());
    }
}

use rmcp::ServiceExt;
use rmcp::service::ServerInitializeError;
use sonarr_core::SonarrClient;

use crate::config::ServerConfig;
use crate::tools::AppTools;

/// Serves the MCP server over stdio.
pub(crate) async fn serve(config: &ServerConfig, api_client: SonarrClient) -> anyhow::Result<()> {
    let tools = AppTools::new(api_client, config.mcp.clone());
    let service = tools
        .serve(rmcp::transport::io::stdio())
        .await
        .map_err(start_failure)?;
    service.waiting().await?;
    Ok(())
}

/// Why the session did not start. The MCP library's own text for a wrong first
/// message quotes that message, which stderr must not repeat.
fn start_failure(error: ServerInitializeError) -> anyhow::Error {
    if let ServerInitializeError::ExpectedInitializeRequest(_) = error {
        anyhow::anyhow!("the client did not start with an initialize request")
    } else {
        error.into()
    }
}

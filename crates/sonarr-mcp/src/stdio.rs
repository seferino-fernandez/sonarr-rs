use rmcp::ServiceExt;
use sonarr_core::SonarrClient;

use crate::config::ServerConfig;
use crate::tools::AppTools;

/// Serves the MCP server over stdio.
pub(crate) async fn serve(config: &ServerConfig, api_client: SonarrClient) -> anyhow::Result<()> {
    let tools = AppTools::new(api_client, config.mcp.clone());
    let service = tools.serve(rmcp::transport::io::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

//! The `sonarr-mcp` binary.

#[tokio::main]
async fn main() -> anyhow::Result<std::process::ExitCode> {
    sonarr_mcp::run().await
}

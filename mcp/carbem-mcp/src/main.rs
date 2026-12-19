//! MCP server (stdio) exposing carbem's carbon emission queries.
//!
//! Credentials come from the environment, never from tool arguments, so they
//! are not exposed to the model: see README.md for the variables per provider.

use carbem::{CarbemClient, parse_emission_query_from_json};
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Provider {
    Azure,
    Ibm,
    Oci,
    Scaleway,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Provider::Azure => "azure",
            Provider::Ibm => "ibm",
            Provider::Oci => "oci",
            Provider::Scaleway => "scaleway",
        }
    }

    // Read per call so credentials rotated in the environment are picked up
    // and a missing one is reported to the model as a tool error.
    fn client_from_env(self) -> carbem::Result<CarbemClient> {
        let builder = CarbemClient::builder();
        Ok(match self {
            Provider::Azure => builder.with_azure_from_env()?,
            Provider::Ibm => builder.with_ibm_from_env()?,
            Provider::Oci => builder.with_oci_from_env()?,
            Provider::Scaleway => builder.with_scaleway_from_env()?,
        }
        .build())
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct GetEmissionsArgs {
    /// Cloud provider to query.
    provider: Provider,
    /// Query payload, same as carbem's `get_emissions` JSON payload:
    /// `start_date` / `end_date` (RFC3339, default: last 30 days), `regions`,
    /// optional `services` / `resources` filters, plus provider-specific fields
    /// (azure: `report_type`, `subscription_list`; ibm: `enterprise_id`;
    /// scaleway: `organization_id`; oci: optional `granularity`, `group_by`).
    #[serde(default)]
    query: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone)]
struct CarbemServer {
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl CarbemServer {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Get carbon emissions (kg CO2eq) from a cloud provider. Returns a JSON array of emission records.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    async fn get_emissions(
        &self,
        Parameters(args): Parameters<GetEmissionsArgs>,
    ) -> Result<String, String> {
        let query = parse_emission_query_from_json(
            args.provider.name(),
            &serde_json::Value::Object(args.query).to_string(),
        )
        .map_err(|e| e.to_string())?;
        let emissions = args
            .provider
            .client_from_env()
            .map_err(|e| e.to_string())?
            .query_emissions(&query)
            .await
            .map_err(|e| e.to_string())?;
        serde_json::to_string(&emissions).map_err(|e| e.to_string())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for CarbemServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "Query carbon emissions of cloud accounts (Azure, IBM Cloud, OCI, Scaleway) \
                 with the get_emissions tool. Only providers whose credentials are set in the \
                 server's environment can be queried.",
            )
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = CarbemServer::new().serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_credentials_is_a_tool_error() {
        // SAFETY: single-threaded test, no other code reads this variable concurrently
        unsafe {
            std::env::remove_var("SCW_SECRET_KEY");
            std::env::remove_var("CARBEM_SCW_SECRET_KEY");
        }
        let args: GetEmissionsArgs = serde_json::from_value(serde_json::json!({
            "provider": "scaleway",
            "query": {"organization_id": "org"}
        }))
        .unwrap();
        let err = CarbemServer::new()
            .get_emissions(Parameters(args))
            .await
            .unwrap_err();
        assert!(err.contains("SCW_SECRET_KEY"), "{err}");
    }
}

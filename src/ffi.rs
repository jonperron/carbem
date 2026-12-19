//! Foreign Function Interface (FFI) layer for Python/TypeScript bindings
//!
//! This module provides simple JSON-based functions that can be easily
//! called from Python using PyO3 or from TypeScript using NAPI-RS.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use serde_json;

use crate::client::CarbemClient;
use crate::error::{CarbemError, Result};
use crate::models::{CarbonEmission, EmissionQuery, TimePeriod};
use crate::providers::azure::AzureConfig;
use crate::providers::config::ProviderQueryConfig;
use crate::providers::ibm::IbmConfig;
use crate::providers::oci::OciConfig;
use crate::providers::scaleway::ScalewayConfig;

/// FFI-friendly function to get emissions using JSON configuration and payload
///
/// This function is designed to be called from Python/TypeScript with simple string parameters:
/// - `provider`: Provider name (e.g., "azure")  
/// - `json_config`: JSON string with provider configuration
/// - `json_payload`: JSON string with query parameters
///
/// # Example
/// ```rust,no_run
/// use carbem::get_emissions;
///
/// #[tokio::main]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let config = r#"{"access_token": "token"}"#;
///     let payload = r#"{"start_date": "2024-01-01T00:00:00Z", "end_date": "2024-02-01T00:00:00Z", "regions": ["sub-id"], "services": null, "resources": null}"#;
///     let emissions = get_emissions("azure", config, payload).await?;
///     Ok(())
/// }
/// ```
pub async fn get_emissions(
    provider: &str,
    json_config: &str,
    json_payload: &str,
) -> Result<Vec<CarbonEmission>> {
    let client = create_client_from_json(provider, json_config)?;
    let query = parse_emission_query_from_json(provider, json_payload)?;
    client.query_emissions(&query).await
}

/// Create a configured client from JSON configuration
fn create_client_from_json(provider: &str, json_config: &str) -> Result<CarbemClient> {
    match provider {
        "azure" => {
            let config: AzureConfig =
                serde_json::from_str(json_config).map_err(CarbemError::Json)?;
            let client = CarbemClient::builder().with_azure(config)?.build();
            Ok(client)
        }
        "ibm" => {
            let config: IbmConfig = serde_json::from_str(json_config).map_err(CarbemError::Json)?;
            let client = CarbemClient::builder().with_ibm(config)?.build();
            Ok(client)
        }
        "oci" => {
            let config: OciConfig = serde_json::from_str(json_config).map_err(CarbemError::Json)?;
            let client = CarbemClient::builder().with_oci(config)?.build();
            Ok(client)
        }
        "scaleway" => {
            let config: ScalewayConfig =
                serde_json::from_str(json_config).map_err(CarbemError::Json)?;
            let client = CarbemClient::builder().with_scaleway(config)?.build();
            Ok(client)
        }
        _ => Err(CarbemError::UnsupportedProvider(provider.to_string())),
    }
}

/// Parse an optional list-of-strings filter. Absent or null means no filter;
/// anything else that is not an array of strings is rejected, since silently
/// dropping a filter would widen the query.
fn parse_string_list(
    payload: &HashMap<String, serde_json::Value>,
    key: &str,
) -> Result<Option<Vec<String>>> {
    match payload.get(key) {
        None => Ok(None),
        Some(value) => serde_json::from_value(value.clone()).map_err(|_| {
            CarbemError::Config(format!(
                "{} must be an array of strings or null, got {}",
                key, value
            ))
        }),
    }
}

/// Parse EmissionQuery from the JSON payload accepted by `get_emissions`
pub fn parse_emission_query_from_json(provider: &str, json_payload: &str) -> Result<EmissionQuery> {
    let payload: HashMap<String, serde_json::Value> =
        serde_json::from_str(json_payload).map_err(CarbemError::Json)?;

    let start_date = match payload.get("start_date") {
        Some(value) => match value.as_str() {
            Some(date_str) => DateTime::parse_from_rfc3339(date_str)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| {
                    CarbemError::Config(format!(
                        "Invalid start_date format '{}': expected RFC3339 format (e.g., '2024-01-01T00:00:00Z')",
                        date_str
                    ))
                })?,
            None => {
                return Err(CarbemError::Config(
                    "start_date must be a string".to_string(),
                ))
            }
        },
        None => Utc::now() - Duration::days(30), // Default to 30 days ago when absent
    };

    let end_date = match payload.get("end_date") {
        Some(value) => match value.as_str() {
            Some(date_str) => DateTime::parse_from_rfc3339(date_str)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| {
                    CarbemError::Config(format!(
                        "Invalid end_date format '{}': expected RFC3339 format (e.g., '2024-01-01T00:00:00Z')",
                        date_str
                    ))
                })?,
            None => {
                return Err(CarbemError::Config(
                    "end_date must be a string".to_string(),
                ))
            }
        },
        None => Utc::now(), // Default to now when absent
    };

    let regions = parse_string_list(&payload, "regions")?.unwrap_or_default();
    let services = parse_string_list(&payload, "services")?;
    let resources = parse_string_list(&payload, "resources")?;

    // Parse provider-specific configuration
    let provider_config = match provider {
        "azure" => {
            // Deserialize Azure-specific config from the payload
            use crate::providers::azure::AzureQueryConfig;
            let config = serde_json::from_value::<AzureQueryConfig>(
                serde_json::to_value(&payload).map_err(CarbemError::Json)?,
            )
            .map_err(|e| {
                CarbemError::Config(format!(
                    "Failed to parse Azure provider configuration: {}.",
                    e
                ))
            })?;
            Some(ProviderQueryConfig::Azure(config))
        }
        "ibm" => {
            // Deserialize IBM-specific config from the payload
            use crate::providers::ibm::IbmQueryConfig;
            let config = serde_json::from_value::<IbmQueryConfig>(
                serde_json::to_value(&payload).map_err(CarbemError::Json)?,
            )
            .map_err(|e| {
                CarbemError::Config(format!(
                    "Failed to parse IBM provider configuration: {}.",
                    e
                ))
            })?;
            Some(ProviderQueryConfig::Ibm(config))
        }
        "oci" => {
            // Deserialize OCI-specific config from the payload (all fields optional)
            use crate::providers::oci::OciQueryConfig;
            let config = serde_json::from_value::<OciQueryConfig>(
                serde_json::to_value(&payload).map_err(CarbemError::Json)?,
            )
            .map_err(|e| {
                CarbemError::Config(format!(
                    "Failed to parse OCI provider configuration: {}.",
                    e
                ))
            })?;
            Some(ProviderQueryConfig::Oci(config))
        }
        "scaleway" => {
            // Deserialize Scaleway-specific config from the payload
            use crate::providers::scaleway::ScalewayQueryConfig;
            let config = serde_json::from_value::<ScalewayQueryConfig>(
                serde_json::to_value(&payload).map_err(CarbemError::Json)?,
            )
            .map_err(|e| {
                CarbemError::Config(format!(
                    "Failed to parse Scaleway provider configuration: {}.",
                    e
                ))
            })?;
            Some(ProviderQueryConfig::Scaleway(config))
        }
        _ => None,
    };

    Ok(EmissionQuery {
        provider: provider.to_string(),
        time_period: TimePeriod {
            start: start_date,
            end: end_date,
        },
        regions,
        services,
        resources,
        provider_config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_emission_query_from_json() {
        let json = r#"{
            "start_date": "2024-01-01T00:00:00Z",
            "end_date": "2024-02-01T00:00:00Z",
            "regions": ["eastus", "westus"],
            "services": ["compute", "storage"],
            "report_type": "MonthlySummaryReport",
            "subscription_list": ["sub-1", "sub-2"]
        }"#;

        let query = parse_emission_query_from_json("azure", json).unwrap();

        assert_eq!(query.provider, "azure");
        assert_eq!(query.regions, vec!["eastus", "westus"]);
        assert_eq!(
            query.services,
            Some(vec!["compute".to_string(), "storage".to_string()])
        );
        assert_eq!(query.resources, None);
    }

    #[test]
    fn test_parse_emission_query_rejects_malformed_filters() {
        let base = r#""report_type": "MonthlySummaryReport", "subscription_list": ["sub-1"]"#;
        for (filter, key) in [
            (r#""regions": "eastus""#, "regions"),
            (r#""regions": ["eastus", 42]"#, "regions"),
            (r#""services": {"compute": true}"#, "services"),
            (r#""resources": [null]"#, "resources"),
        ] {
            let json = format!("{{{}, {}}}", filter, base);
            let err = parse_emission_query_from_json("azure", &json)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains(&format!("{} must be an array of strings", key)),
                "{err}"
            );
        }

        // null and absent still mean "no filter"
        let json = format!(r#"{{"services": null, {}}}"#, base);
        let query = parse_emission_query_from_json("azure", &json).unwrap();
        assert!(query.regions.is_empty());
        assert_eq!(query.services, None);
        assert_eq!(query.resources, None);
    }

    #[test]
    fn test_parse_emission_query_invalid_dates() {
        // Test invalid start_date
        let json_invalid_start = r#"{
            "start_date": "invalid-date",
            "end_date": "2024-02-01T00:00:00Z",
            "regions": ["eastus"],
            "report_type": "MonthlySummaryReport",
            "subscription_list": ["sub-1"]
        }"#;

        let result = parse_emission_query_from_json("azure", json_invalid_start);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Invalid start_date format")
        );

        // Test invalid end_date
        let json_invalid_end = r#"{
            "start_date": "2024-01-01T00:00:00Z",
            "end_date": "not-a-date",
            "regions": ["eastus"],
            "report_type": "MonthlySummaryReport",
            "subscription_list": ["sub-1"]
        }"#;

        let result = parse_emission_query_from_json("azure", json_invalid_end);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Invalid end_date format")
        );

        // Test missing dates (should be OK - uses defaults)
        let json_no_dates = r#"{
            "regions": ["eastus"],
            "report_type": "MonthlySummaryReport",
            "subscription_list": ["sub-1"]
        }"#;

        let result = parse_emission_query_from_json("azure", json_no_dates);
        assert!(result.is_ok());
        // When dates are missing, defaults are used (current time range)
        let query = result.unwrap();
        assert_eq!(query.regions, vec!["eastus"]);
    }

    #[tokio::test]
    #[ignore] // Requires real Azure token
    async fn test_get_emissions_integration() {
        if let Ok(token) = std::env::var("AZURE_TOKEN") {
            let config = format!(r#"{{"access_token": "{}"}}"#, token);
            let payload = r#"{
                "start_date": "2024-01-01T00:00:00Z",
                "end_date": "2024-02-01T00:00:00Z",
                "regions": ["your-subscription-id"]
            }"#;

            let result = get_emissions("azure", &config, payload).await;
            assert!(result.is_ok());
        }
    }
}

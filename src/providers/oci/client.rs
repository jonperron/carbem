use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use reqwest::Client;

use crate::error::{CarbemError, Result};
use crate::models::{CarbonEmission, EmissionMetadata, EmissionQuery, TimePeriod};
use crate::providers::CarbonProvider;
use crate::providers::config::ProviderQueryConfig;

use super::models::*;
use super::signer::OciSigner;

// Usage API carbon emissions endpoint (path includes the API version)
const OCI_CARBON_EMISSIONS_PATH: &str = "/20200107/usageCarbonEmissions";

// Oracle Cloud Infrastructure provider
#[derive(Debug, Clone)]
pub struct OciProvider {
    config: OciConfig,
    signer: Arc<OciSigner>,
    http_client: Client,
}

impl OciProvider {
    // Create a new OCI provider; fails early on a bad region or private key
    pub fn new(config: OciConfig) -> Result<Self> {
        // The region becomes part of the host the signed request is sent to
        if config.region.is_empty()
            || !config
                .region
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(CarbemError::Config(format!(
                "Invalid OCI region '{}': expected an identifier like 'us-ashburn-1'",
                config.region
            )));
        }
        for (name, value) in [
            ("tenancy_id", &config.tenancy_id),
            ("user_id", &config.user_id),
            ("fingerprint", &config.fingerprint),
        ] {
            if value.is_empty() {
                return Err(CarbemError::Config(format!(
                    "OCI {} is required and cannot be empty",
                    name
                )));
            }
        }
        let signer = Arc::new(OciSigner::new(&config)?);
        let http_client = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| CarbemError::Config(format!("Failed to build HTTP client: {}", e)))?;
        Ok(Self {
            config,
            signer,
            http_client,
        })
    }

    // shortcut: commercial realm (oc1) domain only; sovereign/government realms use other domains
    fn host(&self) -> String {
        format!("usageapi.{}.oci.oraclecloud.com", self.config.region)
    }

    // Convert EmissionQuery to the Usage API request body
    fn build_request(&self, query: &EmissionQuery) -> Result<OciCarbonEmissionRequest> {
        let oci_config = match &query.provider_config {
            Some(ProviderQueryConfig::Oci(config)) => config.clone(),
            Some(_) => {
                return Err(CarbemError::Config(
                    "provider_config must be OCI configuration for OCI provider".to_string(),
                ));
            }
            None => OciQueryConfig::default(),
        };

        let mut parts: Vec<OciFilter> = [
            ("region", query.regions.as_slice()),
            ("service", query.services.as_deref().unwrap_or_default()),
            ("resourceId", query.resources.as_deref().unwrap_or_default()),
        ]
        .into_iter()
        .filter(|(_, values)| !values.is_empty())
        .map(|(key, values)| OciFilter {
            operator: "OR".to_string(),
            dimensions: values
                .iter()
                .map(|v| OciDimension {
                    key: key.to_string(),
                    value: v.clone(),
                })
                .collect(),
            filters: Vec::new(),
        })
        .collect();
        let filter = match parts.len() {
            0 => None,
            1 => parts.pop(),
            _ => Some(OciFilter {
                operator: "AND".to_string(),
                dimensions: Vec::new(),
                filters: parts,
            }),
        };

        Ok(OciCarbonEmissionRequest {
            tenant_id: self.config.tenancy_id.clone(),
            time_usage_started: query.time_period.start,
            time_usage_ended: query.time_period.end,
            granularity: oci_config.granularity,
            emission_type: oci_config.emission_type,
            emission_calculation_method: oci_config.emission_calculation_method,
            group_by: oci_config
                .group_by
                .unwrap_or_else(|| vec!["region".to_string(), "service".to_string()]),
            filter,
        })
    }

    fn convert_item(item: &OciCarbonEmissionSummary) -> CarbonEmission {
        let provider_data = serde_json::json!({
            "compartment_id": item.compartment_id,
            "compartment_name": item.compartment_name,
            "resource_id": item.resource_id,
            "resource_name": item.resource_name,
            "sku_part_number": item.sku_part_number,
            "sku_name": item.sku_name,
            "emission_type": item.emission_type,
            "emission_calculation_method": item.emission_calculation_method,
        });
        CarbonEmission {
            provider: "oci".to_string(),
            region: item.region.clone().unwrap_or_else(|| "unknown".to_string()),
            service: item.service.clone(),
            // API returns metric tons, convert to kg
            emissions_kg_co2eq: item.computed_carbon_emission * 1000.0,
            time_period: TimePeriod {
                start: item.time_usage_started,
                end: item.time_usage_ended,
            },
            metadata: Some(EmissionMetadata {
                energy_kwh: None,
                grid_carbon_intensity: None,
                renewable_percentage: None,
                provider_data: Some(provider_data),
            }),
        }
    }
}

#[async_trait]
impl CarbonProvider for OciProvider {
    fn name(&self) -> &'static str {
        "oci"
    }

    async fn get_emissions(&self, query: &EmissionQuery) -> Result<Vec<CarbonEmission>> {
        let body = serde_json::to_vec(&self.build_request(query)?)?;
        let host = self.host();
        let mut emissions = Vec::new();
        let mut page: Option<String> = None;

        // Follow opc-next-page until the last page so no rows are dropped
        loop {
            let path = match &page {
                Some(token) => format!(
                    "{}?page={}",
                    OCI_CARBON_EMISSIONS_PATH,
                    urlencoding::encode(token)
                ),
                None => OCI_CARBON_EMISSIONS_PATH.to_string(),
            };
            let date = Utc::now().format("%a, %d %b %Y %H:%M:%S GMT").to_string();
            let headers = self.signer.sign_post(&host, &path, &body, &date)?;

            let response = self
                .http_client
                .post(format!("https://{}{}", host, path))
                .headers(headers)
                .body(body.clone())
                .send()
                .await
                .map_err(|e| CarbemError::Api(format!("OCI API request failed: {}", e)))?;

            if !response.status().is_success() {
                let status = response.status();
                let error_body = response
                    .text()
                    .await
                    .unwrap_or_else(|_| "Unknown error".to_string());
                return Err(CarbemError::Api(format!(
                    "OCI API returned error {}: {}",
                    status, error_body
                )));
            }

            let next_page = response
                .headers()
                .get("opc-next-page")
                .and_then(|v| v.to_str().ok())
                .map(String::from);
            if next_page.is_some() && next_page == page {
                return Err(CarbemError::Api(
                    "OCI API returned the same opc-next-page token twice".to_string(),
                ));
            }
            page = next_page;
            let aggregation: OciCarbonEmissionAggregation = response.json().await.map_err(|e| {
                CarbemError::Api(format!("Failed to parse OCI API response: {}", e))
            })?;
            emissions.extend(aggregation.items.iter().map(Self::convert_item));

            if page.is_none() {
                return Ok(emissions);
            }
        }
    }

    fn is_configured(&self) -> bool {
        !self.config.tenancy_id.is_empty()
            && !self.config.user_id.is_empty()
            && !self.config.fingerprint.is_empty()
    }

    fn clone_provider(&self) -> Box<dyn CarbonProvider + Send + Sync> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn config() -> OciConfig {
        OciConfig {
            tenancy_id: "ocid1.tenancy.oc1..t".to_string(),
            user_id: "ocid1.user.oc1..u".to_string(),
            fingerprint: "aa:bb".to_string(),
            private_key: super::super::signer::test_private_key_pem().to_string(),
            region: "us-ashburn-1".to_string(),
        }
    }

    fn query() -> EmissionQuery {
        EmissionQuery {
            provider: "oci".to_string(),
            regions: vec!["us-ashburn-1".to_string(), "eu-frankfurt-1".to_string()],
            time_period: TimePeriod {
                start: Utc.with_ymd_and_hms(2025, 5, 1, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2025, 6, 1, 0, 0, 0).unwrap(),
            },
            services: Some(vec!["COMPUTE".to_string()]),
            resources: None,
            provider_config: None,
        }
    }

    #[test]
    fn test_new_rejects_bad_region() {
        let mut c = config();
        c.region = "evil.example/x".to_string();
        assert!(OciProvider::new(c).is_err());
    }

    #[test]
    fn test_new_rejects_empty_identifiers() {
        for field in ["tenancy_id", "user_id", "fingerprint"] {
            let mut c = config();
            match field {
                "tenancy_id" => c.tenancy_id.clear(),
                "user_id" => c.user_id.clear(),
                _ => c.fingerprint.clear(),
            }
            let err = OciProvider::new(c).unwrap_err().to_string();
            assert!(err.contains(field), "{err}");
        }
    }

    #[test]
    fn test_resources_become_filter() {
        let provider = OciProvider::new(config()).unwrap();
        let mut q = query();
        q.regions.clear();
        q.services = None;
        q.resources = Some(vec!["ocid1.instance.oc1..r".to_string()]);
        let body = serde_json::to_value(provider.build_request(&q).unwrap()).unwrap();
        assert_eq!(
            body["filter"],
            serde_json::json!({"operator": "OR", "dimensions": [
                {"key": "resourceId", "value": "ocid1.instance.oc1..r"}
            ]})
        );
    }

    #[test]
    fn test_debug_redacts_private_key() {
        let output = format!("{:?}", OciProvider::new(config()).unwrap());
        assert!(output.contains("<redacted>"));
        assert!(!output.contains("BEGIN PRIVATE KEY"));
    }

    #[test]
    fn test_build_request_body() {
        let provider = OciProvider::new(config()).unwrap();
        let body = serde_json::to_value(provider.build_request(&query()).unwrap()).unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "tenantId": "ocid1.tenancy.oc1..t",
                "timeUsageStarted": "2025-05-01T00:00:00Z",
                "timeUsageEnded": "2025-06-01T00:00:00Z",
                "groupBy": ["region", "service"],
                "filter": {
                    "operator": "AND",
                    "filters": [
                        {"operator": "OR", "dimensions": [
                            {"key": "region", "value": "us-ashburn-1"},
                            {"key": "region", "value": "eu-frankfurt-1"}
                        ]},
                        {"operator": "OR", "dimensions": [
                            {"key": "service", "value": "COMPUTE"}
                        ]}
                    ]
                }
            })
        );
    }

    #[test]
    fn test_build_request_with_config_and_single_filter() {
        let provider = OciProvider::new(config()).unwrap();
        let mut q = query();
        q.services = None;
        q.provider_config = Some(ProviderQueryConfig::Oci(OciQueryConfig {
            granularity: Some(OciGranularity::Monthly),
            emission_type: Some(OciEmissionType::LocationBased),
            emission_calculation_method: None,
            group_by: Some(vec!["compartmentName".to_string()]),
        }));
        let body = serde_json::to_value(provider.build_request(&q).unwrap()).unwrap();
        assert_eq!(body["granularity"], "MONTHLY");
        assert_eq!(body["emissionType"], "LOCATION_BASED");
        assert_eq!(body["groupBy"], serde_json::json!(["compartmentName"]));
        assert_eq!(body["filter"]["operator"], "OR");
        assert_eq!(body["filter"]["dimensions"][0]["key"], "region");
    }

    #[test]
    fn test_convert_item_tons_to_kg() {
        let item: OciCarbonEmissionSummary = serde_json::from_value(serde_json::json!({
            "timeUsageStarted": "2025-05-01T00:00:00Z",
            "timeUsageEnded": "2025-06-01T00:00:00Z",
            "computedCarbonEmission": 0.25,
            "emissionCalculationMethod": "SPEND_BASED",
            "region": "us-ashburn-1",
            "service": "COMPUTE"
        }))
        .unwrap();
        let emission = OciProvider::convert_item(&item);
        assert_eq!(emission.provider, "oci");
        assert_eq!(emission.region, "us-ashburn-1");
        assert_eq!(emission.service.as_deref(), Some("COMPUTE"));
        assert_eq!(emission.emissions_kg_co2eq, 250.0);
    }
}

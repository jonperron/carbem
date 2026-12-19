use async_trait::async_trait;

use crate::error::{CarbemError, Result};
use crate::models::{CarbonEmission, EmissionMetadata, EmissionQuery, TimePeriod};
use crate::providers::CarbonProvider;
use crate::providers::config::ProviderQueryConfig;

use std::time::Duration;

use chrono::SecondsFormat;
use reqwest::{
    Client,
    header::{ACCEPT, HeaderMap, HeaderValue},
    redirect::Policy,
};

use super::models::*;

// Scaleway Environmental Footprint API endpoint
const SCALEWAY_IMPACT_DATA_URL: &str =
    "https://api.scaleway.com/environmental-footprint/v1alpha1/data/query";

// Scaleway provider
#[derive(Debug, Clone)]
pub struct ScalewayProvider {
    config: ScalewayConfig,
    http_client: Client,
}

impl ScalewayProvider {
    // Create a new Scaleway provider instance with configuration
    pub fn new(config: ScalewayConfig) -> Result<Self> {
        // No redirects: reqwest would forward the custom X-Auth-Token header to another host
        let http_client = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| CarbemError::Config(format!("Failed to build HTTP client: {}", e)))?;
        Ok(Self {
            config,
            http_client,
        })
    }

    // Build the API endpoint URL with query parameters (list filters repeat their key)
    fn build_endpoint_url(&self, query: &EmissionQuery) -> Result<String> {
        let scw_config = match &query.provider_config {
            Some(ProviderQueryConfig::Scaleway(config)) => config,
            Some(_) => {
                return Err(CarbemError::Config(
                    "provider_config must be Scaleway configuration for Scaleway provider"
                        .to_string(),
                ));
            }
            None => {
                return Err(CarbemError::Config(
                    "provider_config with Scaleway configuration is required".to_string(),
                ));
            }
        };
        scw_config.validate().map_err(CarbemError::Config)?;

        let mut params = vec![
            ("organization_id", scw_config.organization_id.clone()),
            (
                "start_date",
                query
                    .time_period
                    .start
                    .to_rfc3339_opts(SecondsFormat::AutoSi, true),
            ),
            (
                "end_date",
                query
                    .time_period
                    .end
                    .to_rfc3339_opts(SecondsFormat::AutoSi, true),
            ),
        ];
        let lists: [(&str, Option<&Vec<String>>); 5] = [
            ("regions", Some(&query.regions)),
            ("zones", scw_config.zones.as_ref()),
            ("project_ids", scw_config.project_ids.as_ref()),
            ("service_categories", query.services.as_ref()),
            ("product_categories", scw_config.product_categories.as_ref()),
        ];
        for (key, values) in lists {
            for value in values.into_iter().flatten() {
                params.push((key, value.clone()));
            }
        }

        let query_string: Vec<String> = params
            .iter()
            .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
            .collect();
        Ok(format!(
            "{}?{}",
            SCALEWAY_IMPACT_DATA_URL,
            query_string.join("&")
        ))
    }

    // Build authentication headers for Scaleway API requests
    fn build_headers(&self) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(
            "X-Auth-Token",
            HeaderValue::from_str(&self.config.secret_key)
                .map_err(|e| CarbemError::Config(format!("Invalid secret key: {}", e)))?,
        );
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        Ok(headers)
    }

    // Flatten the project > region > zone > SKU tree into one emission per SKU
    fn convert_response(
        &self,
        response: &ScalewayImpactDataResponse,
        query_time_period: &TimePeriod,
    ) -> Vec<CarbonEmission> {
        let time_period = match (response.start_date, response.end_date) {
            (Some(start), Some(end)) => TimePeriod { start, end },
            _ => query_time_period.clone(),
        };

        let mut emissions = Vec::new();
        for project in &response.projects {
            for region in &project.regions {
                for zone in &region.zones {
                    for sku in &zone.skus {
                        let provider_data = serde_json::json!({
                            "project_id": project.project_id,
                            "zone": zone.zone,
                            "sku": sku.sku,
                            "product_category": sku.product_category,
                            "m3_water_usage": sku.total_sku_impact.m3_water_usage,
                        });
                        emissions.push(CarbonEmission {
                            provider: "scaleway".to_string(),
                            region: region.region.clone(),
                            service: sku.service_category.clone(),
                            emissions_kg_co2eq: sku.total_sku_impact.kg_co2_equivalent,
                            time_period: time_period.clone(),
                            metadata: Some(EmissionMetadata {
                                energy_kwh: None,
                                grid_carbon_intensity: None,
                                renewable_percentage: None,
                                provider_data: Some(provider_data),
                            }),
                        });
                    }
                }
            }
        }
        emissions
    }
}

#[async_trait]
impl CarbonProvider for ScalewayProvider {
    fn name(&self) -> &'static str {
        "scaleway"
    }

    async fn get_emissions(&self, query: &EmissionQuery) -> Result<Vec<CarbonEmission>> {
        let url = self.build_endpoint_url(query)?;
        let headers = self.build_headers()?;

        let response = self
            .http_client
            .get(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| CarbemError::Api(format!("Scaleway API request failed: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unknown error".to_string());
            return Err(CarbemError::Api(format!(
                "Scaleway API returned error {}: {}",
                status, error_body
            )));
        }

        let scw_response: ScalewayImpactDataResponse = response.json().await.map_err(|e| {
            CarbemError::Api(format!("Failed to parse Scaleway API response: {}", e))
        })?;

        Ok(self.convert_response(&scw_response, &query.time_period))
    }

    fn is_configured(&self) -> bool {
        !self.config.secret_key.is_empty()
    }

    fn clone_provider(&self) -> Box<dyn CarbonProvider + Send + Sync> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn provider() -> ScalewayProvider {
        ScalewayProvider::new(ScalewayConfig {
            secret_key: "test-secret".to_string(),
        })
        .unwrap()
    }

    fn query() -> EmissionQuery {
        EmissionQuery {
            provider: "scaleway".to_string(),
            regions: vec!["fr-par".to_string(), "nl-ams".to_string()],
            time_period: TimePeriod {
                start: Utc.with_ymd_and_hms(2025, 5, 1, 0, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2025, 6, 1, 0, 0, 0).unwrap(),
            },
            services: Some(vec!["compute".to_string()]),
            resources: None,
            provider_config: Some(ProviderQueryConfig::Scaleway(ScalewayQueryConfig {
                organization_id: "org-1".to_string(),
                project_ids: Some(vec!["proj-1".to_string()]),
                zones: None,
                product_categories: None,
            })),
        }
    }

    #[test]
    fn test_is_configured() {
        assert!(provider().is_configured());
        let empty = ScalewayProvider::new(ScalewayConfig {
            secret_key: String::new(),
        })
        .unwrap();
        assert!(!empty.is_configured());
    }

    #[test]
    fn test_debug_redacts_secret() {
        let output = format!("{:?}", provider());
        assert!(!output.contains("test-secret"));
        assert!(output.contains("<redacted>"));
    }

    #[test]
    fn test_sub_second_dates_preserved() {
        let mut q = query();
        q.time_period.start = Utc.with_ymd_and_hms(2025, 5, 1, 0, 0, 0).unwrap()
            + chrono::Duration::milliseconds(500);
        let url = provider().build_endpoint_url(&q).unwrap();
        assert!(url.contains("start_date=2025-05-01T00%3A00%3A00.500Z"));
    }

    #[test]
    fn test_build_endpoint_url() {
        let url = provider().build_endpoint_url(&query()).unwrap();
        assert_eq!(
            url,
            "https://api.scaleway.com/environmental-footprint/v1alpha1/data/query\
             ?organization_id=org-1\
             &start_date=2025-05-01T00%3A00%3A00Z\
             &end_date=2025-06-01T00%3A00%3A00Z\
             &regions=fr-par&regions=nl-ams\
             &project_ids=proj-1\
             &service_categories=compute"
        );
    }

    #[test]
    fn test_missing_or_invalid_provider_config() {
        let mut q = query();
        q.provider_config = None;
        assert!(provider().build_endpoint_url(&q).is_err());

        let mut q = query();
        if let Some(ProviderQueryConfig::Scaleway(c)) = &mut q.provider_config {
            c.organization_id.clear();
        }
        let err = provider().build_endpoint_url(&q).unwrap_err().to_string();
        assert!(err.contains("organization_id is required"));
    }

    #[test]
    fn test_convert_response() {
        let body = r#"{
            "start_date": "2025-05-01T00:00:00Z",
            "end_date": "2025-06-01T00:00:00Z",
            "total_impact": {"kg_co2_equivalent": 3.5, "m3_water_usage": 0.2},
            "projects": [{
                "project_id": "proj-1",
                "total_project_impact": {"kg_co2_equivalent": 3.5, "m3_water_usage": 0.2},
                "regions": [{
                    "region": "fr-par",
                    "total_region_impact": {"kg_co2_equivalent": 3.5, "m3_water_usage": 0.2},
                    "zones": [{
                        "zone": "fr-par-1",
                        "total_zone_impact": {"kg_co2_equivalent": 3.5, "m3_water_usage": 0.2},
                        "skus": [
                            {"sku": "sku-a", "total_sku_impact": {"kg_co2_equivalent": 3.0, "m3_water_usage": 0.15},
                             "service_category": "compute", "product_category": "instances"},
                            {"sku": "sku-b", "total_sku_impact": {"kg_co2_equivalent": 0.5, "m3_water_usage": 0.05},
                             "service_category": "storage", "product_category": "block_storage"}
                        ]
                    }]
                }]
            }]
        }"#;
        let response: ScalewayImpactDataResponse = serde_json::from_str(body).unwrap();
        let emissions = provider().convert_response(&response, &query().time_period);

        assert_eq!(emissions.len(), 2);
        assert_eq!(emissions[0].provider, "scaleway");
        assert_eq!(emissions[0].region, "fr-par");
        assert_eq!(emissions[0].service.as_deref(), Some("compute"));
        assert_eq!(emissions[0].emissions_kg_co2eq, 3.0);
        let data = emissions[0]
            .metadata
            .as_ref()
            .unwrap()
            .provider_data
            .as_ref()
            .unwrap();
        assert_eq!(data["zone"], "fr-par-1");
        assert_eq!(data["product_category"], "instances");
    }
}

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================================
// Provider Configuration Types
// ============================================================================

// Configuration for Scaleway provider (authentication)
#[derive(Clone, Deserialize, Serialize)]
pub struct ScalewayConfig {
    // Scaleway API secret key, sent as the X-Auth-Token header
    pub secret_key: String,
}

// Redacted so logging a config or provider never prints the secret
impl std::fmt::Debug for ScalewayConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScalewayConfig")
            .field("secret_key", &"<redacted>")
            .finish()
    }
}

// ============================================================================
// Query Configuration Types
// ============================================================================

// Scaleway query configuration for the Environmental Footprint API.
// Regions come from `EmissionQuery::regions` and service categories
// (e.g. "compute", "storage") from `EmissionQuery::services`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalewayQueryConfig {
    // Mandatory organization ID
    pub organization_id: String,

    // Project IDs to filter by (defaults to all projects)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_ids: Option<Vec<String>>,

    // Zones to filter by, e.g. "fr-par-1" (defaults to all zones)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zones: Option<Vec<String>>,

    // Product categories to filter by, e.g. "instances", "object_storage"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_categories: Option<Vec<String>>,
}

impl ScalewayQueryConfig {
    // Validates that all required fields are present
    pub fn validate(&self) -> Result<(), String> {
        if self.organization_id.is_empty() {
            return Err("organization_id is required and cannot be empty".to_string());
        }
        Ok(())
    }
}

// ============================================================================
// API Response Types (GET /environmental-footprint/v1alpha1/data/query)
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct ScalewayImpact {
    pub(super) kg_co2_equivalent: f64,
    #[serde(default)]
    pub(super) m3_water_usage: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScalewaySkuImpact {
    pub(super) sku: String,
    pub(super) total_sku_impact: ScalewayImpact,
    #[serde(default)]
    pub(super) service_category: Option<String>,
    #[serde(default)]
    pub(super) product_category: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScalewayZoneImpact {
    pub(super) zone: String,
    #[serde(default)]
    pub(super) skus: Vec<ScalewaySkuImpact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScalewayRegionImpact {
    pub(super) region: String,
    #[serde(default)]
    pub(super) zones: Vec<ScalewayZoneImpact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScalewayProjectImpact {
    pub(super) project_id: String,
    #[serde(default)]
    pub(super) regions: Vec<ScalewayRegionImpact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScalewayImpactDataResponse {
    #[serde(default)]
    pub(super) start_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) end_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) projects: Vec<ScalewayProjectImpact>,
}

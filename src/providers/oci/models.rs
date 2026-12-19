use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================================
// Provider Configuration Types
// ============================================================================

// Configuration for Oracle Cloud Infrastructure (API signing key authentication)
#[derive(Clone, Deserialize, Serialize)]
pub struct OciConfig {
    // Tenancy OCID; also the tenant queried for emissions
    pub tenancy_id: String,
    // User OCID owning the API key
    pub user_id: String,
    // Fingerprint of the uploaded public key
    pub fingerprint: String,
    // Unencrypted RSA private key in PEM format (PKCS#8 or PKCS#1)
    pub private_key: String,
    // Home region, e.g. "us-ashburn-1"
    pub region: String,
}

// Redacted so logging a config or provider never prints the private key
impl std::fmt::Debug for OciConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OciConfig")
            .field("tenancy_id", &self.tenancy_id)
            .field("user_id", &self.user_id)
            .field("fingerprint", &self.fingerprint)
            .field("private_key", &"<redacted>")
            .field("region", &self.region)
            .finish()
    }
}

// ============================================================================
// Query Configuration Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OciGranularity {
    Daily,
    Monthly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OciEmissionType {
    MarketBased,
    LocationBased,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OciEmissionCalculationMethod {
    SpendBased,
    PowerBased,
}

// OCI query configuration for the Usage API carbon emissions endpoint.
// Every field is optional; regions and services come from `EmissionQuery`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OciQueryConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granularity: Option<OciGranularity>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emission_type: Option<OciEmissionType>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emission_calculation_method: Option<OciEmissionCalculationMethod>,

    // Dimensions to group by (e.g. "region", "service", "compartmentName").
    // Defaults to ["region", "service"].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<Vec<String>>,
}

// ============================================================================
// API Request Types (POST /20200107/usageCarbonEmissions)
// ============================================================================

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OciCarbonEmissionRequest {
    pub(super) tenant_id: String,
    pub(super) time_usage_started: DateTime<Utc>,
    pub(super) time_usage_ended: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) granularity: Option<OciGranularity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) emission_type: Option<OciEmissionType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) emission_calculation_method: Option<OciEmissionCalculationMethod>,
    pub(super) group_by: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) filter: Option<OciFilter>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OciFilter {
    pub(super) operator: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) dimensions: Vec<OciDimension>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) filters: Vec<OciFilter>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OciDimension {
    pub(super) key: String,
    pub(super) value: String,
}

// ============================================================================
// API Response Types
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct OciCarbonEmissionAggregation {
    #[serde(default)]
    pub(super) items: Vec<OciCarbonEmissionSummary>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OciCarbonEmissionSummary {
    pub(super) time_usage_started: DateTime<Utc>,
    pub(super) time_usage_ended: DateTime<Utc>,
    // Metric tons of CO2e
    pub(super) computed_carbon_emission: f64,
    #[serde(default)]
    pub(super) emission_calculation_method: Option<String>,
    #[serde(default)]
    pub(super) emission_type: Option<String>,
    #[serde(default)]
    pub(super) region: Option<String>,
    #[serde(default)]
    pub(super) service: Option<String>,
    #[serde(default)]
    pub(super) compartment_id: Option<String>,
    #[serde(default)]
    pub(super) compartment_name: Option<String>,
    #[serde(default)]
    pub(super) resource_id: Option<String>,
    #[serde(default)]
    pub(super) resource_name: Option<String>,
    #[serde(default)]
    pub(super) sku_part_number: Option<String>,
    #[serde(default)]
    pub(super) sku_name: Option<String>,
}

use crate::providers::azure::AzureQueryConfig;
use crate::providers::ibm::IbmQueryConfig;
use crate::providers::oci::OciQueryConfig;
use crate::providers::scaleway::ScalewayQueryConfig;
use serde::{Deserialize, Serialize};

/// Provider-specific configuration enum
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "provider", content = "config")]
pub enum ProviderQueryConfig {
    /// Azure-specific query configuration
    #[serde(rename = "azure")]
    Azure(AzureQueryConfig),

    /// IBM Cloud-specific query configuration
    #[serde(rename = "ibm")]
    Ibm(IbmQueryConfig),

    /// Oracle Cloud Infrastructure-specific query configuration
    #[serde(rename = "oci")]
    Oci(OciQueryConfig),

    /// Scaleway-specific query configuration
    #[serde(rename = "scaleway")]
    Scaleway(ScalewayQueryConfig),
}

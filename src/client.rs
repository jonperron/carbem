//! Type-safe builder pattern for CarbemClient

use crate::error::{CarbemError, Result};
use crate::models::{CarbonEmission, EmissionQuery};
use crate::providers::CarbonProvider;
use crate::providers::azure::AzureConfig;
use crate::providers::ibm::IbmConfig;
use crate::providers::registry::ProviderRegistry;
use crate::providers::scaleway::ScalewayConfig;
use serde_json::json;
use std::marker::PhantomData;

/// Type-safe builder for CarbemClient
pub struct CarbemClientBuilder<State> {
    registry: ProviderRegistry,
    providers: Vec<Box<dyn CarbonProvider + Send + Sync>>,
    _state: PhantomData<State>,
}

/// Builder state: No providers configured
pub struct Empty;

/// Builder state: At least one provider configured
pub struct Configured;

impl CarbemClientBuilder<Empty> {
    /// Create a new builder
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            registry: ProviderRegistry::new(),
            providers: Vec::new(),
            _state: PhantomData,
        }
    }

    /// Add Azure provider with explicit config
    pub fn with_azure(mut self, config: AzureConfig) -> Result<CarbemClientBuilder<Configured>> {
        let provider = self.registry.create_provider("azure", json!(config))?;
        self.providers.push(provider);

        Ok(CarbemClientBuilder {
            registry: self.registry,
            providers: self.providers,
            _state: PhantomData,
        })
    }

    /// Add Azure provider from environment
    pub fn with_azure_from_env(self) -> Result<CarbemClientBuilder<Configured>> {
        let access_token = std::env::var("AZURE_TOKEN")
            .or_else(|_| std::env::var("CARBEM_AZURE_ACCESS_TOKEN"))
            .map_err(|_| {
                CarbemError::Config(
                    "AZURE_TOKEN or CARBEM_AZURE_ACCESS_TOKEN environment variable not set"
                        .to_string(),
                )
            })?;

        let config = AzureConfig { access_token };
        self.with_azure(config)
    }

    /// Add IBM provider with explicit config
    pub fn with_ibm(mut self, config: IbmConfig) -> Result<CarbemClientBuilder<Configured>> {
        let provider = self.registry.create_provider("ibm", json!(config))?;
        self.providers.push(provider);

        Ok(CarbemClientBuilder {
            registry: self.registry,
            providers: self.providers,
            _state: PhantomData,
        })
    }

    /// Add IBM provider from environment
    pub fn with_ibm_from_env(self) -> Result<CarbemClientBuilder<Configured>> {
        let api_key = std::env::var("IBM_API_KEY")
            .or_else(|_| std::env::var("CARBEM_IBM_API_KEY"))
            .map_err(|_| {
                CarbemError::Config(
                    "IBM_API_KEY or CARBEM_IBM_API_KEY environment variable not set".to_string(),
                )
            })?;

        let config = IbmConfig { api_key };
        self.with_ibm(config)
    }

    /// Add Scaleway provider with explicit config
    pub fn with_scaleway(
        mut self,
        config: ScalewayConfig,
    ) -> Result<CarbemClientBuilder<Configured>> {
        let provider = self.registry.create_provider("scaleway", json!(config))?;
        self.providers.push(provider);
        Ok(CarbemClientBuilder {
            registry: self.registry,
            providers: self.providers,
            _state: PhantomData,
        })
    }

    /// Add Scaleway provider from environment
    pub fn with_scaleway_from_env(self) -> Result<CarbemClientBuilder<Configured>> {
        let secret_key = std::env::var("SCW_SECRET_KEY")
            .or_else(|_| std::env::var("CARBEM_SCW_SECRET_KEY"))
            .map_err(|_| {
                CarbemError::Config(
                    "SCW_SECRET_KEY or CARBEM_SCW_SECRET_KEY environment variable not set"
                        .to_string(),
                )
            })?;

        self.with_scaleway(ScalewayConfig { secret_key })
    }
}

impl CarbemClientBuilder<Configured> {
    /// Add another Azure provider (for multiple subscriptions)
    pub fn with_azure(mut self, config: AzureConfig) -> Result<Self> {
        let provider = self.registry.create_provider("azure", json!(config))?;
        self.providers.push(provider);
        Ok(self)
    }

    /// Add another IBM provider
    pub fn with_ibm(mut self, config: IbmConfig) -> Result<Self> {
        let provider = self.registry.create_provider("ibm", json!(config))?;
        self.providers.push(provider);
        Ok(self)
    }

    /// Add another Scaleway provider
    pub fn with_scaleway(mut self, config: ScalewayConfig) -> Result<Self> {
        let provider = self.registry.create_provider("scaleway", json!(config))?;
        self.providers.push(provider);
        Ok(self)
    }

    /// Add provider from JSON config
    pub fn with_provider_from_json(
        mut self,
        provider_name: &str,
        config_json: &str,
    ) -> Result<Self> {
        let config: serde_json::Value = serde_json::from_str(config_json)
            .map_err(|e| CarbemError::Config(format!("Invalid JSON config: {}", e)))?;

        let provider = self.registry.create_provider(provider_name, config)?;
        self.providers.push(provider);
        Ok(self)
    }

    /// Build the final client (only available when configured)
    pub fn build(self) -> CarbemClient {
        CarbemClient {
            providers: self.providers,
        }
    }
}

/// Main client with type-safe guarantee of having providers
pub struct CarbemClient {
    providers: Vec<Box<dyn CarbonProvider + Send + Sync>>,
}

impl Clone for CarbemClient {
    fn clone(&self) -> Self {
        Self {
            providers: self.providers.iter().map(|p| p.clone_provider()).collect(),
        }
    }
}

impl CarbemClient {
    /// Create a new builder
    pub fn builder() -> CarbemClientBuilder<Empty> {
        CarbemClientBuilder::new()
    }

    /// Query emissions from every configured instance of `query.provider`
    /// (e.g. several Azure subscriptions or OCI tenancies) and concatenate the
    /// results in the order the providers were added. Any failure fails the
    /// whole query, so a partial result is never returned as if it were complete.
    pub async fn query_emissions(&self, query: &EmissionQuery) -> Result<Vec<CarbonEmission>> {
        let mut matched = false;
        let mut emissions = Vec::new();
        for provider in self.providers.iter().filter(|p| p.name() == query.provider) {
            matched = true;
            emissions.extend(provider.get_emissions(query).await?);
        }
        if !matched {
            return Err(CarbemError::UnsupportedProvider(query.provider.clone()));
        }
        Ok(emissions)
    }

    /// Get all available providers
    pub fn available_providers(&self) -> Vec<&str> {
        self.providers.iter().map(|p| p.name()).collect()
    }

    /// Check if a specific provider is configured
    pub fn has_provider(&self, name: &str) -> bool {
        self.providers.iter().any(|p| p.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TimePeriod;
    use async_trait::async_trait;
    use chrono::Utc;

    // Provider stub: returns one emission tagged with its account, or fails
    #[derive(Clone)]
    struct StubProvider {
        account: &'static str,
        fail: bool,
    }

    #[async_trait]
    impl CarbonProvider for StubProvider {
        fn name(&self) -> &'static str {
            "stub"
        }

        async fn get_emissions(&self, _query: &EmissionQuery) -> Result<Vec<CarbonEmission>> {
            if self.fail {
                return Err(CarbemError::Api(format!("{} failed", self.account)));
            }
            Ok(vec![CarbonEmission {
                provider: "stub".to_string(),
                region: self.account.to_string(),
                service: None,
                emissions_kg_co2eq: 1.0,
                time_period: TimePeriod {
                    start: Utc::now(),
                    end: Utc::now(),
                },
                metadata: None,
            }])
        }

        fn is_configured(&self) -> bool {
            true
        }

        fn clone_provider(&self) -> Box<dyn CarbonProvider + Send + Sync> {
            Box::new(self.clone())
        }
    }

    fn stub_query(provider: &str) -> EmissionQuery {
        EmissionQuery {
            provider: provider.to_string(),
            regions: vec![],
            time_period: TimePeriod {
                start: Utc::now(),
                end: Utc::now(),
            },
            services: None,
            resources: None,
            provider_config: None,
        }
    }

    fn stub_client(stubs: &[(&'static str, bool)]) -> CarbemClient {
        CarbemClient {
            providers: stubs
                .iter()
                .map(|&(account, fail)| {
                    Box::new(StubProvider { account, fail })
                        as Box<dyn CarbonProvider + Send + Sync>
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn test_query_emissions_covers_every_account() {
        let client = stub_client(&[("account-a", false), ("account-b", false)]);
        let emissions = client.query_emissions(&stub_query("stub")).await.unwrap();
        let accounts: Vec<&str> = emissions.iter().map(|e| e.region.as_str()).collect();
        assert_eq!(accounts, vec!["account-a", "account-b"]);
    }

    #[tokio::test]
    async fn test_query_emissions_fails_if_any_account_fails() {
        let client = stub_client(&[("account-a", false), ("account-b", true)]);
        let err = client
            .query_emissions(&stub_query("stub"))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("account-b failed"));
    }

    #[tokio::test]
    async fn test_query_emissions_unknown_provider() {
        let client = stub_client(&[("account-a", false)]);
        let err = client
            .query_emissions(&stub_query("other"))
            .await
            .unwrap_err();
        assert!(matches!(err, CarbemError::UnsupportedProvider(_)));
    }

    #[test]
    fn test_type_safe_builder() {
        // This won't compile without configuring at least one provider
        // let client = CarbemClient::builder().build(); // ❌ Compile error!

        // This will compile
        let config = AzureConfig {
            access_token: "test".to_string(),
        };

        let client = CarbemClient::builder().with_azure(config).unwrap().build(); // ✅ Compiles!

        assert!(client.has_provider("azure"));
    }

    #[test]
    fn test_multiple_providers() {
        let config1 = AzureConfig {
            access_token: "test1".to_string(),
        };
        let config2 = AzureConfig {
            access_token: "test2".to_string(),
        };

        let client = CarbemClient::builder()
            .with_azure(config1)
            .unwrap()
            .with_azure(config2)
            .unwrap()
            .build();

        assert_eq!(client.available_providers().len(), 2);
    }
}

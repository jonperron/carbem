//! Type-safe builder pattern for CarbemClient

use crate::error::{CarbemError, Result};
use crate::models::{CarbonEmission, EmissionQuery};
use crate::providers::CarbonProvider;
use crate::providers::azure::AzureConfig;
use crate::providers::ibm::IbmConfig;
use crate::providers::oci::OciConfig;
use crate::providers::registry::ProviderRegistry;
use crate::providers::scaleway::ScalewayConfig;
use serde_json::json;
use std::collections::HashMap;
use std::marker::PhantomData;

/// Type-safe builder for CarbemClient
pub struct CarbemClientBuilder<State> {
    registry: ProviderRegistry,
    providers: Vec<Box<dyn CarbonProvider + Send + Sync>>,
    // Account labels by index into `providers`
    labels: HashMap<usize, String>,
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
            labels: HashMap::new(),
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
            labels: self.labels,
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
            labels: self.labels,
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

    /// Add OCI provider with explicit config
    pub fn with_oci(mut self, config: OciConfig) -> Result<CarbemClientBuilder<Configured>> {
        let provider = self.registry.create_provider("oci", json!(config))?;
        self.providers.push(provider);
        Ok(CarbemClientBuilder {
            registry: self.registry,
            providers: self.providers,
            labels: self.labels,
            _state: PhantomData,
        })
    }

    /// Add OCI provider from the OCI CLI environment variables
    /// (OCI_CLI_TENANCY, OCI_CLI_USER, OCI_CLI_FINGERPRINT, OCI_CLI_KEY_FILE, OCI_CLI_REGION)
    pub fn with_oci_from_env(self) -> Result<CarbemClientBuilder<Configured>> {
        let var = |name: &str| {
            std::env::var(name)
                .map_err(|_| CarbemError::Config(format!("{} environment variable not set", name)))
        };
        let key_file = var("OCI_CLI_KEY_FILE")?;
        let private_key = std::fs::read_to_string(&key_file).map_err(|e| {
            CarbemError::Config(format!("Cannot read OCI key file '{}': {}", key_file, e))
        })?;

        self.with_oci(OciConfig {
            tenancy_id: var("OCI_CLI_TENANCY")?,
            user_id: var("OCI_CLI_USER")?,
            fingerprint: var("OCI_CLI_FINGERPRINT")?,
            private_key,
            region: var("OCI_CLI_REGION")?,
        })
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
            labels: self.labels,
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

    /// Add another OCI provider
    pub fn with_oci(mut self, config: OciConfig) -> Result<Self> {
        let provider = self.registry.create_provider("oci", json!(config))?;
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

    /// Label the provider added last (e.g. "prod"), so it can be selected
    /// with `CarbemClient::query_emissions_for_account`. Needed as soon as
    /// the same provider is added more than once.
    pub fn with_account_label(mut self, account: &str) -> Result<Self> {
        // Configured state guarantees at least one provider
        let index = self.providers.len() - 1;
        let name = self.providers[index].name();
        if account.is_empty() {
            return Err(CarbemError::Config(
                "account label cannot be empty".to_string(),
            ));
        }
        if self.labels.contains_key(&index) {
            return Err(CarbemError::Config(format!(
                "the last {} provider is already labelled",
                name
            )));
        }
        if self
            .labels
            .iter()
            .any(|(i, label)| label == account && self.providers[*i].name() == name)
        {
            return Err(CarbemError::Config(format!(
                "a {} account is already labelled '{}'",
                name, account
            )));
        }
        self.labels.insert(index, account.to_string());
        Ok(self)
    }

    /// Build the final client (only available when configured)
    pub fn build(self) -> CarbemClient {
        CarbemClient {
            providers: self.providers,
            labels: self.labels,
        }
    }
}

/// Main client with type-safe guarantee of having providers
pub struct CarbemClient {
    providers: Vec<Box<dyn CarbonProvider + Send + Sync>>,
    labels: HashMap<usize, String>,
}

impl Clone for CarbemClient {
    fn clone(&self) -> Self {
        Self {
            providers: self.providers.iter().map(|p| p.clone_provider()).collect(),
            labels: self.labels.clone(),
        }
    }
}

impl CarbemClient {
    /// Create a new builder
    pub fn builder() -> CarbemClientBuilder<Empty> {
        CarbemClientBuilder::new()
    }

    /// Query emissions from the configured `query.provider`. When that
    /// provider was added more than once, this is ambiguous and returns an
    /// error: use `query_emissions_for_account` instead.
    pub async fn query_emissions(&self, query: &EmissionQuery) -> Result<Vec<CarbonEmission>> {
        match self.matching(&query.provider).as_slice() {
            [] => Err(CarbemError::UnsupportedProvider(query.provider.clone())),
            [index] => self.providers[*index].get_emissions(query).await,
            several => Err(CarbemError::Config(format!(
                "{} {} accounts are configured; use query_emissions_for_account with one of: {}",
                several.len(),
                query.provider,
                self.account_list(several)
            ))),
        }
    }

    /// Query emissions from the `query.provider` instance labelled `account`
    /// with `CarbemClientBuilder::with_account_label`
    pub async fn query_emissions_for_account(
        &self,
        account: &str,
        query: &EmissionQuery,
    ) -> Result<Vec<CarbonEmission>> {
        let matching = self.matching(&query.provider);
        if matching.is_empty() {
            return Err(CarbemError::UnsupportedProvider(query.provider.clone()));
        }
        match matching
            .iter()
            .find(|i| self.labels.get(i).map(String::as_str) == Some(account))
        {
            Some(index) => self.providers[*index].get_emissions(query).await,
            None => Err(CarbemError::Config(format!(
                "no {} account labelled '{}'; configured: {}",
                query.provider,
                account,
                self.account_list(&matching)
            ))),
        }
    }

    // Indices of the providers with this name, in the order they were added
    fn matching(&self, name: &str) -> Vec<usize> {
        (0..self.providers.len())
            .filter(|i| self.providers[*i].name() == name)
            .collect()
    }

    fn account_list(&self, indices: &[usize]) -> String {
        indices
            .iter()
            .map(|i| {
                self.labels
                    .get(i)
                    .map_or("<unlabelled>".to_string(), |l| format!("'{}'", l))
            })
            .collect::<Vec<_>>()
            .join(", ")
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

    // Provider stub: returns one emission tagged with its account
    #[derive(Clone)]
    struct StubProvider {
        account: &'static str,
    }

    #[async_trait]
    impl CarbonProvider for StubProvider {
        fn name(&self) -> &'static str {
            "stub"
        }

        async fn get_emissions(&self, _query: &EmissionQuery) -> Result<Vec<CarbonEmission>> {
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

    fn stub_client(stubs: &[(Option<&'static str>, &'static str)]) -> CarbemClient {
        let mut client = CarbemClient {
            providers: Vec::new(),
            labels: HashMap::new(),
        };
        for (index, &(label, account)) in stubs.iter().enumerate() {
            client.providers.push(Box::new(StubProvider { account }));
            if let Some(label) = label {
                client.labels.insert(index, label.to_string());
            }
        }
        client
    }

    #[tokio::test]
    async fn test_single_account_needs_no_label() {
        let client = stub_client(&[(None, "account-a")]);
        let emissions = client.query_emissions(&stub_query("stub")).await.unwrap();
        assert_eq!(emissions[0].region, "account-a");
    }

    #[tokio::test]
    async fn test_several_accounts_are_selected_by_label() {
        let client = stub_client(&[(Some("prod"), "account-a"), (Some("dev"), "account-b")]);

        let err = client
            .query_emissions(&stub_query("stub"))
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("query_emissions_for_account"), "{err}");
        assert!(err.contains("'prod', 'dev'"), "{err}");

        let emissions = client
            .query_emissions_for_account("dev", &stub_query("stub"))
            .await
            .unwrap();
        assert_eq!(emissions.len(), 1);
        assert_eq!(emissions[0].region, "account-b");

        let err = client
            .query_emissions_for_account("staging", &stub_query("stub"))
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("no stub account labelled 'staging'"), "{err}");
    }

    #[tokio::test]
    async fn test_unknown_provider() {
        let client = stub_client(&[(Some("prod"), "account-a")]);
        for result in [
            client.query_emissions(&stub_query("other")).await,
            client
                .query_emissions_for_account("prod", &stub_query("other"))
                .await,
        ] {
            assert!(matches!(result, Err(CarbemError::UnsupportedProvider(_))));
        }
    }

    #[test]
    fn test_with_account_label_rejects_duplicates() {
        let azure = |token: &str| AzureConfig {
            access_token: token.to_string(),
        };
        let builder = CarbemClient::builder()
            .with_azure(azure("t1"))
            .unwrap()
            .with_account_label("prod")
            .unwrap();
        assert!(builder.with_account_label("other").is_err());

        let builder = CarbemClient::builder()
            .with_azure(azure("t1"))
            .unwrap()
            .with_account_label("prod")
            .unwrap()
            .with_azure(azure("t2"))
            .unwrap();
        let Err(err) = builder.with_account_label("prod") else {
            panic!("duplicate label must be rejected");
        };
        let err = err.to_string();
        assert!(err.contains("already labelled 'prod'"), "{err}");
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

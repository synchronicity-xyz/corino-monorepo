use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    // Core service configuration
    pub key_generation_interval_ms: u64,
    pub enable_http_server: bool,
    pub http_port: u16,

    // Lit Protocol configuration
    pub lit_network: String,
    pub lit_chain: Option<String>,

    // Adapter configurations
    pub generation_adapter: String,
    pub access_control_adapter: String,
    pub storage_adapter: String,
    pub broadcast_adapter: String,

    // Generation adapter config
    pub generation_keysize: Option<u32>,

    // Access control config
    pub access_control_network: Option<String>,
    pub access_control_chain: Option<String>,
    pub access_control_contract_address: Option<String>,
    pub access_control_function_name: Option<String>,
    pub access_control_expected_value: Option<String>,
    pub custom_access_control: Option<String>,

    // Storage adapter config
    pub storage_endpoint: Option<String>,
    pub storage_capacity: Option<u32>,

    // Broadcast adapter config
    pub broadcast_webhook_url: Option<String>,
    pub broadcast_api_key: Option<String>,
    pub broadcast_timeout: Option<u64>,
    pub broadcast_use_colors: Option<bool>,
    pub broadcast_include_metadata: Option<bool>,

    // Rollup configuration
    pub rollup_url: Option<String>,
    pub rollup_private_key: Option<String>,
    pub enable_rollup_transactions: bool,

    // Legacy notification config (for backward compatibility)
    pub notification_webhook: Option<String>,
    pub notification_api_key: Option<String>,

    // Testing/mock configuration
    pub use_mock_lit_protocol: bool,
    pub mock_lit_encryption_delay_ms: Option<u64>,

    // Additional environment variables
    pub extra_config: HashMap<String, String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok(); // Load .env file if it exists

        let config = Config {
            // Core configuration with validation
            key_generation_interval_ms: env::var("KEY_GENERATION_INTERVAL_MS")
                .unwrap_or_else(|_| "60000".to_string())
                .parse::<u64>()?
                .max(30000), // Minimum 30 seconds like TypeScript version

            enable_http_server: env::var("ENABLE_HTTP_SERVER")
                .unwrap_or_else(|_| "false".to_string())
                .parse()?,

            http_port: env::var("HTTP_PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()?,

            // Lit Protocol configuration
            lit_network: env::var("LIT_NETWORK").unwrap_or_else(|_| "datil-dev".to_string()),
            lit_chain: env::var("LIT_CHAIN").ok(),

            // Adapter selection
            generation_adapter: env::var("GENERATION_ADAPTER")
                .unwrap_or_else(|_| "aes256".to_string()),
            access_control_adapter: env::var("ACCESS_CONTROL_ADAPTER")
                .unwrap_or_else(|_| "lit-protocol".to_string()),
            storage_adapter: Self::determine_storage_adapter(),
            broadcast_adapter: Self::determine_broadcast_adapter(),

            // Generation adapter config
            generation_keysize: env::var("GENERATION_KEYSIZE")
                .ok()
                .and_then(|s| s.parse().ok()),

            // Access control config
            access_control_network: env::var("ACCESS_CONTROL_NETWORK").ok(),
            access_control_chain: env::var("ACCESS_CONTROL_CHAIN").ok(),
            access_control_contract_address: env::var("ACCESS_CONTROL_CONTRACT_ADDRESS").ok(),
            access_control_function_name: env::var("ACCESS_CONTROL_FUNCTION_NAME").ok(),
            access_control_expected_value: env::var("ACCESS_CONTROL_EXPECTED_VALUE").ok(),
            custom_access_control: env::var("CUSTOM_ACCESS_CONTROL").ok(),

            // Storage config
            storage_endpoint: env::var("STORAGE_ENDPOINT").ok(),
            storage_capacity: env::var("STORAGE_CAPACITY")
                .ok()
                .and_then(|s| s.parse().ok()),

            // Broadcast config
            broadcast_webhook_url: env::var("BROADCAST_WEBHOOK_URL")
                .ok()
                .or_else(|| env::var("BROADCAST_WEBHOOKURL").ok()),
            broadcast_api_key: env::var("BROADCAST_APIKEY").ok(),
            broadcast_timeout: env::var("BROADCAST_TIMEOUT")
                .ok()
                .and_then(|s| s.parse().ok()),
            broadcast_use_colors: env::var("BROADCAST_USECOLORS")
                .ok()
                .and_then(|s| s.parse().ok()),
            broadcast_include_metadata: env::var("BROADCAST_INCLUDEMETADATA")
                .ok()
                .and_then(|s| s.parse().ok()),

            // Rollup configuration
            rollup_url: env::var("ROLLUP_URL").ok(),
            rollup_private_key: env::var("ROLLUP_PRIVATE_KEY").ok(),
            enable_rollup_transactions: env::var("ENABLE_ROLLUP_TRANSACTIONS")
                .unwrap_or_else(|_| "false".to_string())
                .parse()?,

            // Legacy notification config
            notification_webhook: env::var("NOTIFICATION_WEBHOOK").ok(),
            notification_api_key: env::var("NOTIFICATION_API_KEY").ok(),

            // Testing/mock configuration
            use_mock_lit_protocol: env::var("USE_MOCK_LIT_PROTOCOL")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .unwrap_or(false),
            mock_lit_encryption_delay_ms: env::var("MOCK_LIT_ENCRYPTION_DELAY_MS")
                .ok()
                .and_then(|s| s.parse().ok()),

            // Collect all remaining env vars for adapter-specific config
            extra_config: Self::collect_extra_config(),
        };

        config.validate()?;
        Ok(config)
    }

    fn determine_storage_adapter() -> String {
        // Check for explicit adapter setting first
        if let Ok(adapter) = env::var("STORAGE_ADAPTER") {
            return adapter;
        }

        // Legacy behavior: if STORAGE_ENDPOINT is set, determine adapter type
        if let Ok(endpoint) = env::var("STORAGE_ENDPOINT") {
            if endpoint == "console" {
                return "console".to_string();
            } else if endpoint.starts_with("http") {
                return "http".to_string();
            }
        }

        "console".to_string() // Default
    }

    fn determine_broadcast_adapter() -> String {
        // Debug: Log ALL broadcast-related environment variables
        eprintln!("DEBUG: Broadcast-related environment variables:");
        eprintln!("  BROADCAST_ADAPTER: {:?}", env::var("BROADCAST_ADAPTER"));
        eprintln!(
            "  BROADCAST_WEBHOOK_URL: {:?}",
            env::var("BROADCAST_WEBHOOK_URL")
        );
        eprintln!(
            "  BROADCAST_WEBHOOKURL: {:?}",
            env::var("BROADCAST_WEBHOOKURL")
        );
        eprintln!(
            "  NOTIFICATION_WEBHOOK: {:?}",
            env::var("NOTIFICATION_WEBHOOK")
        );

        // Check for explicit adapter setting first
        if let Ok(adapter) = env::var("BROADCAST_ADAPTER") {
            eprintln!("DEBUG: Using explicit BROADCAST_ADAPTER: {}", adapter);
            return adapter;
        }

        // Legacy behavior: if webhook URL is set, use webhook adapter
        if env::var("BROADCAST_WEBHOOK_URL").is_ok()
            || env::var("BROADCAST_WEBHOOKURL").is_ok()
            || env::var("NOTIFICATION_WEBHOOK").is_ok()
        {
            eprintln!("DEBUG: Webhook URL detected, using webhook adapter");
            return "webhook".to_string();
        }

        eprintln!("DEBUG: No adapter configured, defaulting to console");
        "console".to_string() // Default
    }

    fn collect_extra_config() -> HashMap<String, String> {
        env::vars()
            .filter(|(key, _)| {
                // Collect any env vars that might be adapter-specific
                key.starts_with("GENERATION_")
                    || key.starts_with("STORAGE_")
                    || key.starts_with("BROADCAST_")
                    || key.starts_with("ACCESS_CONTROL_")
            })
            .collect()
    }

    fn validate(&self) -> Result<()> {
        // Validate interval
        if self.key_generation_interval_ms < 30000 {
            return Err(anyhow!(
                "KEY_GENERATION_INTERVAL_MS must be at least 30000 (30 seconds)"
            ));
        }

        // Validate adapters exist
        let valid_generation_adapters = ["aes256", "rsa", "libsodium"];
        if !valid_generation_adapters.contains(&self.generation_adapter.as_str()) {
            return Err(anyhow!(
                "Invalid GENERATION_ADAPTER: {}",
                self.generation_adapter
            ));
        }

        let valid_storage_adapters = ["console", "lru-cache", "http"];
        if !valid_storage_adapters.contains(&self.storage_adapter.as_str()) {
            return Err(anyhow!("Invalid STORAGE_ADAPTER: {}", self.storage_adapter));
        }

        let valid_broadcast_adapters = ["console", "webhook"];
        if !valid_broadcast_adapters.contains(&self.broadcast_adapter.as_str()) {
            return Err(anyhow!(
                "Invalid BROADCAST_ADAPTER: {}",
                self.broadcast_adapter
            ));
        }

        // Validate webhook config if using webhook adapter
        if self.broadcast_adapter == "webhook" {
            let has_webhook_url =
                self.broadcast_webhook_url.is_some() || self.notification_webhook.is_some();
            if !has_webhook_url {
                return Err(anyhow!(
                    "Webhook adapter requires BROADCAST_WEBHOOK_URL or NOTIFICATION_WEBHOOK"
                ));
            }
        }

        Ok(())
    }

    pub fn get_generation_interval(&self) -> Duration {
        Duration::from_millis(self.key_generation_interval_ms)
    }

    pub fn get_broadcast_timeout(&self) -> Duration {
        Duration::from_millis(self.broadcast_timeout.unwrap_or(5000))
    }

    // Helper method to get webhook URL with fallback to legacy config
    pub fn get_webhook_url(&self) -> Option<String> {
        self.broadcast_webhook_url
            .clone()
            .or_else(|| self.notification_webhook.clone())
    }

    // Helper method to get API key with fallback to legacy config
    pub fn get_api_key(&self) -> Option<String> {
        self.broadcast_api_key
            .clone()
            .or_else(|| self.notification_api_key.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_env_vars() {
        env::remove_var("KEY_GENERATION_INTERVAL_MS");
        env::remove_var("ENABLE_HTTP_SERVER");
        env::remove_var("HTTP_PORT");
        env::remove_var("LIT_NETWORK");
        env::remove_var("LIT_CHAIN");
        env::remove_var("GENERATION_ADAPTER");
        env::remove_var("ACCESS_CONTROL_ADAPTER");
        env::remove_var("STORAGE_ADAPTER");
        env::remove_var("BROADCAST_ADAPTER");
        env::remove_var("GENERATION_KEYSIZE");
        env::remove_var("STORAGE_ENDPOINT");
        env::remove_var("STORAGE_CAPACITY");
        env::remove_var("BROADCAST_WEBHOOKURL");
        env::remove_var("BROADCAST_APIKEY");
        env::remove_var("BROADCAST_TIMEOUT");
        env::remove_var("BROADCAST_USECOLORS");
        env::remove_var("BROADCAST_INCLUDEMETADATA");
        env::remove_var("NOTIFICATION_WEBHOOK");
        env::remove_var("NOTIFICATION_API_KEY");
    }

    #[test]
    fn test_default_config() {
        clear_env_vars();

        let config = Config::from_env().expect("Failed to create default config");

        assert_eq!(config.key_generation_interval_ms, 60000);
        // Note: enable_http_server, storage_adapter, and broadcast_adapter may come from .env file
        assert_eq!(config.http_port, 3000);
        assert_eq!(config.lit_network, "datil-dev");
        assert_eq!(config.generation_adapter, "aes256");
        assert_eq!(config.access_control_adapter, "lit-protocol");
    }

    #[test]
    fn test_custom_interval() {
        clear_env_vars();
        env::set_var("KEY_GENERATION_INTERVAL_MS", "45000");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.key_generation_interval_ms, 45000);

        clear_env_vars();
    }

    #[test]
    fn test_minimum_interval_enforcement() {
        clear_env_vars();
        env::set_var("KEY_GENERATION_INTERVAL_MS", "15000");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.key_generation_interval_ms, 30000); // Should be raised to minimum

        clear_env_vars();
    }

    #[test]
    fn test_enable_http_server() {
        clear_env_vars();
        env::set_var("ENABLE_HTTP_SERVER", "true");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.enable_http_server, true);

        clear_env_vars();
    }

    #[test]
    fn test_custom_http_port() {
        clear_env_vars();
        env::set_var("HTTP_PORT", "8080");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.http_port, 8080);

        clear_env_vars();
    }

    #[test]
    fn test_custom_lit_network() {
        clear_env_vars();
        env::set_var("LIT_NETWORK", "datil");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.lit_network, "datil");

        clear_env_vars();
    }

    #[test]
    fn test_generation_adapter_selection() {
        let adapters = vec!["aes256", "rsa", "libsodium"];

        for adapter in adapters {
            clear_env_vars();
            env::set_var("GENERATION_ADAPTER", adapter);

            let config = Config::from_env().expect("Failed to create config");
            assert_eq!(config.generation_adapter, adapter);
        }

        clear_env_vars();
    }

    #[test]
    fn test_invalid_generation_adapter() {
        clear_env_vars();
        env::set_var("GENERATION_ADAPTER", "invalid");

        let result = Config::from_env();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Invalid GENERATION_ADAPTER"));

        clear_env_vars();
    }

    #[test]
    fn test_storage_adapter_explicit() {
        clear_env_vars();
        env::set_var("STORAGE_ADAPTER", "lru-cache");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.storage_adapter, "lru-cache");

        clear_env_vars();
    }

    #[test]
    fn test_storage_adapter_from_endpoint_console() {
        clear_env_vars();
        env::set_var("STORAGE_ENDPOINT", "console");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.storage_adapter, "console");

        clear_env_vars();
    }

    #[test]
    fn test_storage_adapter_explicit_override() {
        clear_env_vars();
        env::set_var("STORAGE_ADAPTER", "http");
        env::set_var("STORAGE_ENDPOINT", "http://localhost:3000");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.storage_adapter, "http");

        clear_env_vars();
    }

    #[test]
    fn test_invalid_storage_adapter() {
        clear_env_vars();
        env::set_var("STORAGE_ADAPTER", "invalid");

        let result = Config::from_env();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Invalid STORAGE_ADAPTER"));

        clear_env_vars();
    }

    #[test]
    fn test_broadcast_adapter_explicit() {
        clear_env_vars();
        env::set_var("BROADCAST_ADAPTER", "webhook");
        env::set_var("BROADCAST_WEBHOOKURL", "http://example.com/webhook");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.broadcast_adapter, "webhook");

        clear_env_vars();
    }

    #[test]
    fn test_broadcast_adapter_explicit_override() {
        clear_env_vars();
        env::set_var("BROADCAST_ADAPTER", "webhook");
        env::set_var("BROADCAST_WEBHOOKURL", "http://example.com/webhook");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.broadcast_adapter, "webhook");

        clear_env_vars();
    }

    #[test]
    fn test_broadcast_adapter_legacy_override() {
        clear_env_vars();
        env::set_var("BROADCAST_ADAPTER", "webhook");
        env::set_var("NOTIFICATION_WEBHOOK", "http://example.com/notify");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.broadcast_adapter, "webhook");

        clear_env_vars();
    }

    #[test]
    fn test_webhook_adapter_requires_url() {
        clear_env_vars();
        env::set_var("BROADCAST_ADAPTER", "webhook");
        // No URL set

        let result = Config::from_env();
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Webhook adapter requires"));

        clear_env_vars();
    }

    #[test]
    fn test_get_generation_interval() {
        clear_env_vars();
        env::set_var("KEY_GENERATION_INTERVAL_MS", "90000");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(
            config.get_generation_interval(),
            Duration::from_millis(90000)
        );

        clear_env_vars();
    }

    #[test]
    fn test_get_broadcast_timeout_default() {
        clear_env_vars();

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.get_broadcast_timeout(), Duration::from_millis(5000));

        clear_env_vars();
    }

    #[test]
    fn test_get_broadcast_timeout_custom() {
        clear_env_vars();
        env::set_var("BROADCAST_TIMEOUT", "10000");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.get_broadcast_timeout(), Duration::from_millis(10000));

        clear_env_vars();
    }

    #[test]
    fn test_get_webhook_url_primary() {
        clear_env_vars();
        env::set_var("BROADCAST_WEBHOOKURL", "http://primary.com/hook");
        env::set_var("NOTIFICATION_WEBHOOK", "http://legacy.com/hook");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(
            config.get_webhook_url(),
            Some("http://primary.com/hook".to_string())
        );

        clear_env_vars();
    }

    #[test]
    fn test_get_webhook_url_legacy_fallback() {
        clear_env_vars();
        env::set_var("NOTIFICATION_WEBHOOK", "http://legacy.com/hook");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(
            config.get_webhook_url(),
            Some("http://legacy.com/hook".to_string())
        );

        clear_env_vars();
    }

    #[test]
    fn test_get_api_key_primary() {
        clear_env_vars();
        env::set_var("BROADCAST_APIKEY", "primary-key");
        env::set_var("NOTIFICATION_API_KEY", "legacy-key");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.get_api_key(), Some("primary-key".to_string()));

        clear_env_vars();
    }

    #[test]
    fn test_get_api_key_legacy_fallback() {
        clear_env_vars();
        env::set_var("NOTIFICATION_API_KEY", "legacy-key");

        let config = Config::from_env().expect("Failed to create config");
        assert_eq!(config.get_api_key(), Some("legacy-key".to_string()));

        clear_env_vars();
    }

    #[test]
    fn test_config_serialization() {
        let config = Config {
            key_generation_interval_ms: 60000,
            enable_http_server: true,
            http_port: 3000,
            lit_network: "datil-dev".to_string(),
            lit_chain: Some("ethereum".to_string()),
            generation_adapter: "aes256".to_string(),
            access_control_adapter: "lit-protocol".to_string(),
            storage_adapter: "console".to_string(),
            broadcast_adapter: "console".to_string(),
            generation_keysize: Some(256),
            access_control_network: None,
            access_control_chain: None,
            access_control_contract_address: None,
            access_control_function_name: None,
            access_control_expected_value: None,
            custom_access_control: None,
            storage_endpoint: None,
            storage_capacity: None,
            broadcast_webhook_url: None,
            broadcast_api_key: None,
            broadcast_timeout: Some(5000),
            use_mock_lit_protocol: false,
            mock_lit_encryption_delay_ms: None,
            broadcast_use_colors: Some(true),
            broadcast_include_metadata: Some(true),
            notification_webhook: None,
            notification_api_key: None,
            extra_config: HashMap::new(),
            rollup_url: None,
            rollup_private_key: None,
            enable_rollup_transactions: false,
        };

        let json = serde_json::to_string(&config).expect("Failed to serialize");
        let deserialized: Config = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(config, deserialized);
    }
}

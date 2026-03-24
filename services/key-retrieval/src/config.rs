use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyRetrievalConfig {
    #[serde(rename = "apiEndpoint")]
    pub api_endpoint: String,
    #[serde(rename = "apiKey")]
    pub api_key: Option<String>,
    #[serde(rename = "litNetwork")]
    pub lit_network: String,
    pub chain: String,
    #[serde(rename = "dstackConfig")]
    pub dstack_config: DstackConfig,
    #[serde(rename = "websocketUrl")]
    pub websocket_url: Option<String>,
    #[serde(rename = "slotDelay")]
    pub slot_delay: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DstackConfig {
    #[serde(rename = "keyId")]
    pub key_id: String,
    pub chain: String,
    #[serde(rename = "dstackUrl")]
    pub dstack_url: Option<String>,
    #[serde(rename = "keyPath")]
    pub key_path: Option<String>,
    #[serde(rename = "simulatorMode")]
    pub simulator_mode: bool,
}

impl KeyRetrievalConfig {
    pub fn from_env() -> Result<Self, anyhow::Error> {
        dotenvy::dotenv().ok();

        let chain = std::env::var("CHAIN").unwrap_or_else(|_| "baseSepolia".to_string());
        let simulator_mode = std::env::var("DSTACK_SIMULATOR_MODE")
            .map(|v| v.to_lowercase() == "true")
            .unwrap_or(true); // Default to simulator mode for development

        // Choose the appropriate endpoint based on simulator mode
        let dstack_url = if simulator_mode {
            std::env::var("DSTACK_SIMULATOR_ENDPOINT").ok()
        } else {
            std::env::var("DSTACK_URL").ok()
        };

        Ok(KeyRetrievalConfig {
            api_endpoint: std::env::var("API_ENDPOINT")
                .unwrap_or_else(|_| "http://localhost:3000".to_string()),
            api_key: std::env::var("API_KEY").ok(),
            lit_network: std::env::var("LIT_NETWORK").unwrap_or_else(|_| "datil-dev".to_string()),
            chain: chain.clone(),
            dstack_config: DstackConfig {
                key_id: std::env::var("DSTACK_KEY_ID").unwrap_or_else(|_| "eth-wallet".to_string()),
                chain,
                dstack_url,
                key_path: None, // Will use default derivation path
                simulator_mode,
            },
            websocket_url: std::env::var("WEBSOCKET_URL")
                .ok()
                .or_else(|| Some("ws://localhost:12346/sequencer/events/ws".to_string())),
            slot_delay: std::env::var("SLOT_DELAY")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(10), // Default to 10 slots delay
        })
    }
}

pub fn get_webhook_auth_key() -> Option<String> {
    std::env::var("WEBHOOK_AUTH_KEY").ok()
}

pub fn get_port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3001)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn setup_test_env() {
        env::remove_var("API_ENDPOINT");
        env::remove_var("API_KEY");
        env::remove_var("LIT_NETWORK");
        env::remove_var("CHAIN");
        env::remove_var("DSTACK_KEY_ID");
        env::remove_var("DSTACK_URL");
        env::remove_var("WEBHOOK_AUTH_KEY");
        env::remove_var("PORT");
    }

    #[test]
    fn test_config_from_env_with_defaults() {
        setup_test_env();

        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");

        assert_eq!(config.api_endpoint, "http://localhost:3000");
        assert_eq!(config.api_key, None);
        assert_eq!(config.lit_network, "datil-dev");
        assert_eq!(config.chain, "baseSepolia");
        assert_eq!(config.dstack_config.key_id, "eth-wallet");
        assert_eq!(config.dstack_config.chain, "baseSepolia");
        assert_eq!(config.dstack_config.dstack_url, None);
        assert_eq!(config.dstack_config.key_path, None);
    }

    #[test]
    fn test_config_with_api_endpoint() {
        setup_test_env();
        env::set_var("API_ENDPOINT", "https://api.example.com");

        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(config.api_endpoint, "https://api.example.com");

        setup_test_env();
    }

    #[test]
    fn test_config_with_api_key() {
        setup_test_env();
        env::set_var("API_KEY", "test-api-key-123");

        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(config.api_key, Some("test-api-key-123".to_string()));

        setup_test_env();
    }

    #[test]
    fn test_config_with_custom_lit_network() {
        setup_test_env();
        env::set_var("LIT_NETWORK", "datil");

        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(config.lit_network, "datil");

        setup_test_env();
    }

    #[test]
    fn test_config_with_custom_chain() {
        setup_test_env();
        env::set_var("CHAIN", "ethereum");

        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(config.chain, "ethereum");
        assert_eq!(config.dstack_config.chain, "ethereum");

        setup_test_env();
    }

    #[test]
    fn test_config_with_custom_dstack_key_id() {
        setup_test_env();
        env::set_var("DSTACK_KEY_ID", "custom-wallet");

        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(config.dstack_config.key_id, "custom-wallet");

        setup_test_env();
    }

    #[test]
    fn test_config_dstack_url_optional() {
        setup_test_env();

        // Without DSTACK_URL
        let config = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(config.dstack_config.dstack_url, None);

        // With DSTACK_URL
        env::set_var("DSTACK_URL", "unix:///var/run/dstack.sock");
        let config_with_url = KeyRetrievalConfig::from_env().expect("Failed to create config");
        assert_eq!(
            config_with_url.dstack_config.dstack_url,
            Some("unix:///var/run/dstack.sock".to_string())
        );

        setup_test_env();
    }

    #[test]
    fn test_config_serialization() {
        let config = KeyRetrievalConfig {
            api_endpoint: "http://localhost:3000".to_string(),
            api_key: Some("test-key".to_string()),
            lit_network: "datil-dev".to_string(),
            chain: "baseSepolia".to_string(),
            dstack_config: DstackConfig {
                key_id: "eth-wallet".to_string(),
                chain: "baseSepolia".to_string(),
                dstack_url: Some("/var/run/dstack.sock".to_string()),
                key_path: None,
                simulator_mode: false,
            },
            websocket_url: None,
            slot_delay: 1,
        };

        let json_str = serde_json::to_string(&config).expect("Failed to serialize");
        let deserialized: KeyRetrievalConfig =
            serde_json::from_str(&json_str).expect("Failed to deserialize");

        assert_eq!(config, deserialized);
    }

    #[test]
    fn test_dstack_config_serialization() {
        let dstack_config = DstackConfig {
            key_id: "wallet-1".to_string(),
            chain: "optimism".to_string(),
            dstack_url: None,
            key_path: Some("/path/to/key".to_string()),
            simulator_mode: false,
        };

        let json_str = serde_json::to_string(&dstack_config).expect("Failed to serialize");
        let deserialized: DstackConfig =
            serde_json::from_str(&json_str).expect("Failed to deserialize");

        assert_eq!(dstack_config, deserialized);
    }

    #[test]
    fn test_get_webhook_auth_key() {
        setup_test_env();

        // Without webhook auth key
        assert_eq!(get_webhook_auth_key(), None);

        // With webhook auth key
        env::set_var("WEBHOOK_AUTH_KEY", "webhook-secret-123");
        assert_eq!(
            get_webhook_auth_key(),
            Some("webhook-secret-123".to_string())
        );

        setup_test_env();
    }

    #[test]
    fn test_get_port_default() {
        setup_test_env();

        assert_eq!(get_port(), 3001);
    }

    #[test]
    fn test_get_port_custom() {
        setup_test_env();

        env::set_var("PORT", "8080");
        assert_eq!(get_port(), 8080);

        setup_test_env();
    }

    #[test]
    fn test_get_port_invalid_falls_back_to_default() {
        setup_test_env();

        env::set_var("PORT", "not-a-number");
        assert_eq!(get_port(), 3001);

        env::set_var("PORT", "-1");
        assert_eq!(get_port(), 3001);

        setup_test_env();
    }
}

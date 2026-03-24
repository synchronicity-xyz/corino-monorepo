//! Common utilities for end-to-end tests

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Once;
use std::time::Duration;
use tokio::time::{sleep, timeout};
use tracing_subscriber;

static INIT: Once = Once::new();

/// Setup tracing for e2e tests
pub fn setup_e2e_tracing() {
    INIT.call_once(|| {
        tracing_subscriber::fmt()
            .with_env_filter("info,key_generation=debug,key_retrieval=debug")
            .with_test_writer()
            .init();
    });
}

/// Configuration for running services in tests
#[derive(Clone)]
pub struct ServiceConfig {
    pub key_generation_port: u16,
    pub key_retrieval_port: u16,
    pub webhook_auth_key: String,
    pub api_key: String,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            key_generation_port: 3000,
            key_retrieval_port: 3001,
            webhook_auth_key: "test-webhook-auth".to_string(),
            api_key: "test-api-key".to_string(),
        }
    }
}

/// Manages running services for e2e tests
pub struct ServiceManager {
    pub config: ServiceConfig,
    key_generation_process: Option<Child>,
    key_retrieval_process: Option<Child>,
}

impl ServiceManager {
    pub fn new(config: ServiceConfig) -> Self {
        Self {
            config,
            key_generation_process: None,
            key_retrieval_process: None,
        }
    }

    /// Start both services with proper configuration
    pub async fn start_services(&mut self) -> Result<(), anyhow::Error> {
        tracing::info!("Starting key-generation service...");
        self.start_key_generation_service().await?;

        tracing::info!("Starting key-retrieval service...");
        self.start_key_retrieval_service().await?;

        // Wait for services to be ready
        self.wait_for_services_ready().await?;

        tracing::info!("All services started successfully");
        Ok(())
    }

    async fn start_key_generation_service(&mut self) -> Result<(), anyhow::Error> {
        // First build the service to ensure it's up to date
        let build_output = Command::new("cargo")
            .args(&["build", "--bin", "key-generation"])
            .current_dir("../../../") // Go to workspace root
            .output()?;

        if !build_output.status.success() {
            return Err(anyhow::anyhow!(
                "Failed to build key-generation service: {}",
                String::from_utf8_lossy(&build_output.stderr)
            ));
        }

        tracing::info!("Built key-generation service successfully");

        // Load environment variables from test config file
        // Use absolute path since we'll change directory later
        let env_file_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".env.key-generation");
        let mut env_vars = Vec::new();

        if env_file_path.exists() {
            tracing::info!("Found env file, loading...");
            let env_content = fs::read_to_string(&env_file_path)?;
            for line in env_content.lines() {
                let line = line.trim();
                if !line.is_empty() && !line.starts_with('#') {
                    if let Some((key, value)) = line.split_once('=') {
                        env_vars.push((key.to_string(), value.to_string()));
                    }
                }
            }
        } else {
            tracing::warn!("Env file not found at: {:?}", env_file_path);
        }

        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--bin", "key-generation"])
            .current_dir("../../../") // Run from workspace root
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Apply environment variables from file
        for (key, value) in env_vars {
            cmd.env(key, value);
        }

        // Override specific values for test configuration
        cmd.env("HTTP_PORT", self.config.key_generation_port.to_string())
            .env(
                "BROADCAST_WEBHOOK_URL",
                format!(
                    "http://localhost:{}/webhook",
                    self.config.key_retrieval_port
                ),
            )
            .env("BROADCAST_API_KEY", &self.config.api_key);

        let child = cmd.spawn()?;
        self.key_generation_process = Some(child);
        Ok(())
    }

    async fn start_key_retrieval_service(&mut self) -> Result<(), anyhow::Error> {
        // First build the service to ensure it's up to date
        let build_output = Command::new("cargo")
            .args(&["build", "--bin", "key-retrieval"])
            .current_dir("../../../") // Go to workspace root
            .output()?;

        if !build_output.status.success() {
            return Err(anyhow::anyhow!(
                "Failed to build key-retrieval service: {}",
                String::from_utf8_lossy(&build_output.stderr)
            ));
        }

        tracing::info!("Built key-retrieval service successfully");

        // Load environment variables from test config file
        // Use absolute path since we'll change directory later
        let env_file_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".env.key-retrieval");
        let mut env_vars = Vec::new();

        if env_file_path.exists() {
            let env_content = fs::read_to_string(&env_file_path)?;
            for line in env_content.lines() {
                let line = line.trim();
                if !line.is_empty() && !line.starts_with('#') {
                    if let Some((key, value)) = line.split_once('=') {
                        env_vars.push((key.to_string(), value.to_string()));
                    }
                }
            }
        }

        let mut cmd = Command::new("cargo");
        cmd.args(&["run", "--bin", "key-retrieval"])
            .current_dir("../../../") // Run from workspace root
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Apply environment variables from file
        for (key, value) in env_vars {
            cmd.env(key, value);
        }

        // Override specific values for test configuration
        cmd.env("PORT", self.config.key_retrieval_port.to_string())
            .env(
                "API_ENDPOINT",
                format!("http://localhost:{}", self.config.key_generation_port),
            )
            .env("API_KEY", &self.config.api_key)
            .env("WEBHOOK_AUTH_KEY", &self.config.webhook_auth_key);

        let child = cmd.spawn()?;
        self.key_retrieval_process = Some(child);
        Ok(())
    }

    async fn wait_for_services_ready(&self) -> Result<(), anyhow::Error> {
        let client = reqwest::Client::new();
        let key_gen_health = format!(
            "http://localhost:{}/health",
            self.config.key_generation_port
        );
        let key_ret_health = format!("http://localhost:{}/health", self.config.key_retrieval_port);

        // Wait for key-generation service
        timeout(Duration::from_secs(60), async {
            loop {
                match client.get(&key_gen_health).send().await {
                    Ok(response) if response.status().is_success() => break,
                    _ => sleep(Duration::from_millis(500)).await,
                }
            }
        })
        .await
        .map_err(|_| anyhow::anyhow!("Key-generation service failed to start"))?;

        // Wait for key-retrieval service
        timeout(Duration::from_secs(60), async {
            loop {
                match client.get(&key_ret_health).send().await {
                    Ok(response) if response.status().is_success() => break,
                    _ => sleep(Duration::from_millis(500)).await,
                }
            }
        })
        .await
        .map_err(|_| anyhow::anyhow!("Key-retrieval service failed to start"))?;

        Ok(())
    }

    /// Stop all services
    pub fn stop_services(&mut self) {
        if let Some(mut process) = self.key_generation_process.take() {
            tracing::info!("Stopping key-generation service...");
            if let Err(e) = process.kill() {
                tracing::warn!("Error killing key-generation process: {}", e);
            }
            match process.wait() {
                Ok(status) => {
                    tracing::info!("Key-generation service stopped with status: {}", status)
                }
                Err(e) => tracing::warn!("Error waiting for key-generation process: {}", e),
            }
        }

        if let Some(mut process) = self.key_retrieval_process.take() {
            tracing::info!("Stopping key-retrieval service...");
            if let Err(e) = process.kill() {
                tracing::warn!("Error killing key-retrieval process: {}", e);
            }
            match process.wait() {
                Ok(status) => {
                    tracing::info!("Key-retrieval service stopped with status: {}", status)
                }
                Err(e) => tracing::warn!("Error waiting for key-retrieval process: {}", e),
            }
        }
    }

    /// Check if services are still running and healthy
    pub async fn are_services_healthy(&self) -> bool {
        let client = reqwest::Client::new();
        let key_gen_health = format!(
            "http://localhost:{}/health",
            self.config.key_generation_port
        );
        let key_ret_health = format!("http://localhost:{}/health", self.config.key_retrieval_port);

        let kg_healthy = client
            .get(&key_gen_health)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);

        let kr_healthy = client
            .get(&key_ret_health)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);

        kg_healthy && kr_healthy
    }
}

impl Drop for ServiceManager {
    fn drop(&mut self) {
        self.stop_services();
    }
}

/// Create an HTTP client for e2e tests
pub fn create_e2e_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("Failed to create e2e HTTP client")
}

/// Helper to wait for a key to be generated and available
pub async fn wait_for_key_generation(
    client: &reqwest::Client,
    key_gen_url: &str,
    timeout_duration: Duration,
) -> Result<uuid::Uuid, anyhow::Error> {
    let keys_url = format!("{}/keys", key_gen_url);

    timeout(timeout_duration, async {
        loop {
            match client.get(&keys_url).send().await {
                Ok(response) if response.status().is_success() => {
                    if let Ok(text) = response.text().await {
                        // Parse response to check if any keys are available
                        if let Ok(keys_data) = serde_json::from_str::<serde_json::Value>(&text) {
                            if let Some(keys) = keys_data.as_array() {
                                if !keys.is_empty() {
                                    // Return the first key ID
                                    if let Some(key_id_str) =
                                        keys[0].get("id").and_then(|v| v.as_str())
                                    {
                                        if let Ok(key_id) = uuid::Uuid::parse_str(key_id_str) {
                                            return Ok(key_id);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            sleep(Duration::from_millis(1000)).await;
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("Timeout waiting for key generation"))?
}

/// Helper functions for TEE contract interaction
///
/// Re-exported from contract_helpers module for backwards compatibility.
/// For new code, prefer using contract_helpers directly.
pub mod tee_helpers {
    use serde_json::json;

    /// Generate a mock TEE address for testing
    pub fn generate_mock_tee_address() -> String {
        // In real tests, this would be a valid TEE address registered on the contract
        "0x1234567890123456789012345678901234567890".to_string()
    }

    /// Generate an invalid address for negative testing  
    pub fn generate_invalid_address() -> String {
        "0x0000000000000000000000000000000000000000".to_string()
    }

    /// Create TEE contract access control condition for testing
    pub fn create_tee_access_control_condition(contract_address: &str) -> serde_json::Value {
        json!([{
            "conditionType": "evmContract",
            "contractAddress": contract_address,
            "functionName": "isTeeActive",
            "functionParams": [":userAddress"],
            "functionAbi": {
                "inputs": [{"name": "taddress", "type": "address"}],
                "name": "isTeeActive",
                "outputs": [{"name": "", "type": "bool"}],
                "stateMutability": "view",
                "type": "function"
            },
            "chain": "sepolia",
            "returnValueTest": {"comparator": "=", "value": true}
        }])
    }

    /// Create comprehensive TeeManagement contract ABI for testing
    pub fn get_tee_management_abi() -> serde_json::Value {
        json!([
            {
                "inputs": [{"name": "taddress", "type": "address"}],
                "name": "isTeeActive",
                "outputs": [{"name": "", "type": "bool"}],
                "stateMutability": "view",
                "type": "function"
            },
            {
                "inputs": [{"name": "id", "type": "uint256"}],
                "name": "getTeeActive",
                "outputs": [{"name": "", "type": "bool"}],
                "stateMutability": "view",
                "type": "function"
            },
            {
                "inputs": [{"name": "id", "type": "uint256"}],
                "name": "getTeeWallet",
                "outputs": [{"name": "", "type": "address"}],
                "stateMutability": "view",
                "type": "function"
            },
            {
                "inputs": [
                    {"name": "quote", "type": "bytes"},
                    {"name": "role", "type": "uint8"},
                    {"name": "teeIpPort", "type": "string"},
                    {"name": "delegateWallet", "type": "address"}
                ],
                "name": "onboardTEE",
                "outputs": [{"name": "success", "type": "bool"}],
                "stateMutability": "payable",
                "type": "function"
            },
            {
                "inputs": [{"name": "teeAddress", "type": "address"}],
                "name": "activateTee",
                "outputs": [],
                "stateMutability": "nonpayable",
                "type": "function"
            },
            {
                "inputs": [{"name": "deTee", "type": "address"}],
                "name": "deactivateTee",
                "outputs": [],
                "stateMutability": "nonpayable",
                "type": "function"
            }
        ])
    }

    /// Create mock authentication context for key retrieval
    pub fn create_mock_auth_context() -> serde_json::Value {
        json!({
            "signature": "0x...", // In real tests, this would be a valid signature
            "message": "Auth message for key retrieval",
            "timestamp": chrono::Utc::now().timestamp()
        })
    }
}

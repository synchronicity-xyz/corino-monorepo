use crate::config::KeyRetrievalConfig;
use crate::types::*;
use alloy_signer_local::PrivateKeySigner;
use anyhow::{anyhow, Result};
use base64::prelude::*;
use chrono::Utc;
use dashmap::DashMap;
use futures_util::{SinkExt, StreamExt};
use lit_rust_sdk::types::{
    EvmContractCondition, LitAbility, LitResourceAbilityRequest, LitResourceAbilityRequestResource,
    SessionSignatures,
};
use lit_rust_sdk::{
    AccessControlCondition, DecryptRequest, DecryptResponse, LitNetwork, LitNodeClient,
    LitNodeClientConfig,
};
use reqwest::Client;
use std::sync::{Arc, Mutex};
use tokio_tungstenite::{connect_async, tungstenite::Message};

type WebSocketSender = Arc<
    Mutex<
        Option<
            futures_util::stream::SplitSink<
                tokio_tungstenite::WebSocketStream<
                    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
                >,
                Message,
            >,
        >,
    >,
>;
use tracing::{debug, info, warn};

#[derive(Clone)]
pub struct KeyRetrievalService {
    config: KeyRetrievalConfig,
    http_client: Client,
    key_cache: Arc<DashMap<String, EncryptedKeyData>>,
    connected: Arc<std::sync::atomic::AtomicBool>,
    lit_client: Arc<Mutex<Option<Arc<LitNodeClient>>>>,
    ws_sender: WebSocketSender,
}

impl KeyRetrievalService {
    pub fn new(config: KeyRetrievalConfig) -> Self {
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            config,
            http_client,
            key_cache: Arc::new(DashMap::new()),
            connected: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            lit_client: Arc::new(Mutex::new(None)), // Will be initialized in initialize()
            ws_sender: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn initialize(&self) -> Result<()> {
        info!("Initializing Key Retrieval Service");
        let lit_network_enum = match self.config.lit_network.as_str() {
            "datil" => LitNetwork::Datil,
            "datil-dev" => LitNetwork::DatilDev,
            "datil-test" => LitNetwork::DatilTest,
            _ => LitNetwork::DatilDev, // Default to dev network
        };

        let lit_config = LitNodeClientConfig {
            lit_network: lit_network_enum,
            debug: false,
            alert_when_unauthorized: true,
            check_node_attestation: false,
            connect_timeout: std::time::Duration::from_secs(10),
        };

        let mut lit_client = LitNodeClient::new(lit_config)
            .await
            .map_err(|e| anyhow!("Failed to create Lit client: {}", e))?;

        lit_client
            .connect()
            .await
            .map_err(|e| anyhow!("Failed to connect to Lit Protocol nodes: {}", e))?;
        info!(
            "Connected to Lit Protocol nodes on network {:?}",
            lit_network_enum
        );

        {
            let mut client_lock = self.lit_client.lock().unwrap();
            *client_lock = Some(Arc::new(lit_client));
        }

        if let Some(ws_url) = &self.config.websocket_url {
            if let Err(e) = self.connect_websocket(ws_url).await {
                warn!("Failed to connect to WebSocket: {}", e);
            }
        }

        self.connected
            .store(true, std::sync::atomic::Ordering::SeqCst);
        info!("Key Retrieval Service initialized successfully");
        Ok(())
    }

    pub async fn refresh_session_signatures(&self) -> Result<()> {
        info!("Session signatures are created fresh for each decryption request");
        Ok(())
    }

    pub async fn fetch_encrypted_key(&self, key_id: &str) -> Result<EncryptedKeyData> {
        if let Some(cached_key) = self.key_cache.get(key_id) {
            return Ok(cached_key.clone());
        }

        let encrypted_key = self.fetch_encrypted_key_from_api(key_id).await?;
        self.key_cache
            .insert(key_id.to_string(), encrypted_key.clone());

        Ok(encrypted_key)
    }

    async fn fetch_encrypted_key_from_api(&self, key_id: &str) -> Result<EncryptedKeyData> {
        let url = format!("{}/keys/{}", self.config.api_endpoint, key_id);
        let mut request = self.http_client.get(&url);

        if let Some(api_key) = &self.config.api_key {
            request = request.bearer_auth(api_key);
        }

        let response = request
            .send()
            .await
            .map_err(|e| anyhow!("API request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "API request failed: {} {}",
                response.status(),
                response.status().canonical_reason().unwrap_or("Unknown")
            ));
        }

        let api_data: serde_json::Value = response
            .json()
            .await
            .map_err(|e| anyhow!("Failed to parse API response: {}", e))?;

        // Parse as KeyGenerationPayload and return the encrypted_key data
        let key_gen_payload = serde_json::from_value::<KeyGenerationPayload>(api_data)
            .map_err(|e| anyhow!("Failed to parse key data: {}", e))?;

        Ok(key_gen_payload.encrypted_key)
    }

    async fn get_dstack_wallet(&self) -> Result<PrivateKeySigner> {
        use dstack_sdk::dstack_client::DstackClient;
        use dstack_sdk::ethereum::to_account;

        // Create Dstack client with socket path
        let socket_path = self
            .config
            .dstack_config
            .dstack_url
            .clone()
            .unwrap_or_else(|| "/var/run/dstack.sock".to_string());
        let dstack_client = DstackClient::new(Some(&socket_path));

        // Get the private key from Dstack
        let key_response = dstack_client
            .get_key(
                Some(self.config.dstack_config.key_id.clone()),
                Some("signing".to_string()),
            )
            .await
            .map_err(|e| anyhow!("Failed to get key from Dstack: {}", e))?;

        // Get the account/signer from the key
        let account = to_account(&key_response)
            .map_err(|e| anyhow!("Failed to derive account from key: {}", e))?;

        Ok(account)
    }

    async fn create_local_session_signatures(
        &self,
        lit_client: &LitNodeClient,
    ) -> Result<(SessionSignatures, String)> {
        // Get the dstack wallet (this should be the same wallet used during encryption)
        let wallet = self.get_dstack_wallet().await?;

        let wallet_address = format!("0x{:x}", wallet.address());

        // Create resource ability requests for access control condition decryption
        let resource_ability_requests = vec![LitResourceAbilityRequest {
            resource: LitResourceAbilityRequestResource {
                resource: "*".to_string(),
                resource_prefix: "lit-accesscontrolcondition".to_string(),
            },
            ability: LitAbility::AccessControlConditionDecryption.to_string(),
        }];

        // Set expiration to 10 minutes from now
        let expiration = (chrono::Utc::now() + chrono::Duration::minutes(10)).to_rfc3339();

        // Set ETHEREUM_RPC_URL environment variable based on chain
        let rpc_url = match self.config.chain.as_str() {
            "baseSepolia" => "https://sepolia.base.org",
            "base" => "https://mainnet.base.org",
            "ethereum" => "https://eth.llamarpc.com",
            "sepolia" => "https://eth-sepolia.public.blastapi.io",
            _ => "https://eth.llamarpc.com", // Default to ethereum mainnet
        };
        std::env::set_var("ETHEREUM_RPC_URL", rpc_url);

        // Create local session signatures
        let session_sigs = lit_client
            .get_local_session_sigs(&wallet, resource_ability_requests, &expiration)
            .await
            .map_err(|e| anyhow!("Failed to create local session signatures: {}", e))?;

        Ok((session_sigs, wallet_address))
    }

    pub async fn decrypt_key(&self, encrypted_key: &EncryptedKeyData) -> Result<Vec<u8>> {
        // Get the Lit client from storage
        let lit_client = {
            let client_lock = self.lit_client.lock().unwrap();
            client_lock
                .as_ref()
                .ok_or_else(|| anyhow!("Lit client not initialized"))?
                .clone()
        };

        // Create fresh local session signatures using dstack wallet
        let (session_sigs, _user_address_from_session) =
            self.create_local_session_signatures(&lit_client).await?;

        // Validate access control conditions
        let has_access_conditions = !encrypted_key.access_control_conditions.is_empty();
        let has_evm_conditions = !encrypted_key
            .metadata
            .lit_format
            .evm_contract_conditions
            .is_empty();

        if !has_access_conditions && !has_evm_conditions {
            return Err(anyhow!(
                "No access control conditions found in encrypted key data"
            ));
        }

        // Determine the appropriate conditions to use based on what was stored
        let (acc_conditions, evm_conditions) = if let Ok(evm_conds) =
            serde_json::from_value::<Vec<EvmContractCondition>>(serde_json::Value::Array(
                encrypted_key.access_control_conditions.clone(),
            )) {
            (None, Some(evm_conds))
        } else if let Ok(simple_conds) = serde_json::from_value::<Vec<AccessControlCondition>>(
            serde_json::Value::Array(encrypted_key.access_control_conditions.clone()),
        ) {
            (Some(simple_conds), None)
        } else {
            return Err(anyhow!("Failed to parse stored access control conditions"));
        };

        // Create DecryptRequest with the appropriate conditions type
        let decrypt_request = DecryptRequest {
            ciphertext: encrypted_key.metadata.lit_format.ciphertext.clone(),
            data_to_encrypt_hash: encrypted_key
                .metadata
                .lit_format
                .data_to_encrypt_hash
                .clone(),
            access_control_conditions: acc_conditions.clone(),
            evm_contract_conditions: evm_conditions.clone(),
            sol_rpc_conditions: None,
            unified_access_control_conditions: None,
            chain: Some(encrypted_key.metadata.chain.clone()), // Use the chain from the stored conditions
            session_sigs: session_sigs.clone(),
        };

        if lit_client.connected_nodes().is_empty() {
            return Err(anyhow!(
                "No Lit nodes connected - cannot perform decryption"
            ));
        }

        let decrypt_result = lit_client.decrypt(decrypt_request).await;

        let DecryptResponse { decrypted_data } =
            decrypt_result.map_err(|e| anyhow!("Client-side decryption failed: {}", e))?;

        info!(
            "Successfully decrypted key '{}' using client-side decryption - got {} bytes",
            encrypted_key.metadata.id,
            decrypted_data.len()
        );

        Ok(decrypted_data)
    }

    pub async fn retrieve_and_decrypt_key(&self, key_id: &str) -> Result<KeyRetrievalResult> {
        let encrypted_key = self.fetch_encrypted_key(key_id).await?;
        let decrypted_data = self.decrypt_key(&encrypted_key).await?;

        Ok(KeyRetrievalResult {
            key_id: encrypted_key.metadata.id,
            decrypted_data: base64::prelude::BASE64_STANDARD.encode(decrypted_data),
            metadata: KeyRetrievalMetadata {
                timestamp: Some(
                    chrono::DateTime::parse_from_rfc3339(&encrypted_key.metadata.timestamp)
                        .map_err(|e| anyhow!("Invalid timestamp format: {}", e))?
                        .timestamp_millis(),
                ),
                chain: encrypted_key.metadata.lit_format.chain,
            },
        })
    }

    pub async fn list_available_keys(&self, limit: usize) -> Result<KeyListResponse> {
        let url = format!("{}/keys", self.config.api_endpoint);
        let mut request = self
            .http_client
            .get(&url)
            .query(&[("limit", limit.to_string())]);

        if let Some(api_key) = &self.config.api_key {
            request = request.bearer_auth(api_key);
        }

        let response = request
            .send()
            .await
            .map_err(|e| anyhow!("API request failed: {}", e))?;

        if !response.status().is_success() {
            return Err(anyhow!(
                "API request failed: {} {}",
                response.status(),
                response.status().canonical_reason().unwrap_or("Unknown")
            ));
        }

        let key_list: KeyListResponse = response
            .json()
            .await
            .map_err(|e| anyhow!("Failed to parse API response: {}", e))?;

        Ok(key_list)
    }

    pub fn get_status(&self) -> StatusResponse {
        StatusResponse {
            connected: self.connected.load(std::sync::atomic::Ordering::SeqCst),
            has_session_sigs: true, // Session signatures created per request
            config: ServiceConfig {
                api_endpoint: self.config.api_endpoint.clone(),
                lit_network: self.config.lit_network.clone(),
                chain: self.config.chain.clone(),
                key_id: self.config.dstack_config.key_id.clone(),
                slot_delay: self.config.slot_delay,
                simulator_mode: self.config.dstack_config.simulator_mode,
            },
            timestamp: Utc::now(),
        }
    }

    pub async fn handle_webhook(&self, payload: WebhookPayload) -> Result<()> {
        match payload {
            WebhookPayload::Broadcast(event) => {
                tracing::debug!(
                    "Received broadcast event: {} for key: {} at slot: {:?}",
                    event.event_type,
                    event.key_id,
                    event.slot_number
                );
                if event.event_type == "key_available" {
                    info!(
                        "Received key available broadcast for key: {} at slot: {:?}",
                        event.key_id, event.slot_number
                    );
                }
                Ok(())
            }
            WebhookPayload::KeyGeneration(key_gen) => {
                info!(
                    "Received key generation payload for key: {} with slot: {:?}",
                    key_gen.key_id, key_gen.slot_number
                );

                // Cache the encrypted key data directly
                let key_id = key_gen.key_id.clone();
                self.key_cache
                    .insert(key_gen.key_id.clone(), key_gen.encrypted_key.clone());

                // Forward key to WebSocket if configured
                if self.config.websocket_url.is_some() {
                    if let Err(e) = self.forward_key_to_websocket(&key_gen).await {
                        warn!("Failed to forward key {} to WebSocket: {}", key_id, e);
                    }
                }

                Ok(())
            }
            WebhookPayload::RollupEvent(rollup_event) => {
                if rollup_event.event_type == "event"
                    && rollup_event.key == "KeyManagement/KeyGenerated"
                {
                    info!(
                        "Received KeyGenerated rollup event for key hash: {} at slot: {}",
                        rollup_event.value.key_generated.key_hash,
                        rollup_event.value.key_generated.slot_number
                    );

                    // Process the rollup event directly
                    if let Err(e) = self
                        .process_rollup_key_generated_event(&rollup_event.value.key_generated)
                        .await
                    {
                        warn!("Failed to process rollup KeyGenerated event: {}", e);
                        return Err(e);
                    }
                }

                Ok(())
            }
        }
    }

    async fn connect_websocket(&self, ws_url: &str) -> Result<()> {
        info!("Connecting to WebSocket at {}", ws_url);

        // Add timeout for WebSocket connection
        let connect_future = connect_async(ws_url);
        let (ws_stream, _) =
            tokio::time::timeout(std::time::Duration::from_secs(5), connect_future)
                .await
                .map_err(|_| anyhow!("WebSocket connection timed out after 5 seconds"))?
                .map_err(|e| anyhow!("Failed to connect to WebSocket {}: {}", ws_url, e))?;

        let (ws_sender, mut ws_receiver) = ws_stream.split();

        // Store the sender for later use
        {
            let mut sender_lock = self.ws_sender.lock().unwrap();
            *sender_lock = Some(ws_sender);
        }

        // Start a task to listen for incoming WebSocket events
        let service_clone = self.clone();
        tokio::spawn(async move {
            while let Some(msg) = ws_receiver.next().await {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Err(e) = service_clone.handle_websocket_message(&text).await {
                            warn!("Failed to handle WebSocket message: {}", e);
                        }
                    }
                    Ok(Message::Close(_)) => {
                        info!("WebSocket connection closed");
                        break;
                    }
                    Err(e) => {
                        warn!("WebSocket error: {}", e);
                        break;
                    }
                    _ => {} // Ignore other message types
                }
            }
        });

        info!("Successfully connected to WebSocket");
        debug!("WebSocket connected to rollup at {}", ws_url);
        Ok(())
    }

    async fn forward_key_to_websocket(&self, key_gen: &KeyGenerationPayload) -> Result<()> {
        // Calculate the target slot number: current slot + delay
        let target_slot_number = if let Some(current_slot) = key_gen.slot_number {
            current_slot + self.config.slot_delay
        } else {
            // If no slot number provided, use just the delay from a default base
            self.config.slot_delay
        };

        // Create a key generation message to send to the rollup
        let key_message = serde_json::json!({
            "method": "submit_transaction",
            "params": {
                "transaction": {
                    "key_generation": {
                        "key_id": key_gen.key_id,
                        "encrypted_key": key_gen.encrypted_key,
                        "slot_number": target_slot_number,
                        "timestamp": chrono::Utc::now().to_rfc3339()
                    }
                }
            }
        });

        let message_text = serde_json::to_string(&key_message)
            .map_err(|e| anyhow!("Failed to serialize key message: {}", e))?;

        // Get a mutable reference to the sender and clone it to avoid holding the lock
        let sender_option = {
            let mut sender_guard = self.ws_sender.lock().unwrap();
            sender_guard.take()
        };

        if let Some(mut ws_sender) = sender_option {
            let result = ws_sender
                .send(Message::Text(message_text))
                .await
                .map_err(|e| anyhow!("Failed to send WebSocket message: {}", e));

            // Put the sender back
            {
                let mut sender_guard = self.ws_sender.lock().unwrap();
                *sender_guard = Some(ws_sender);
            }

            match result {
                Ok(_) => {
                    info!(
                        "Successfully forwarded key {} to WebSocket with slot_number {} (original: {:?}, delay: {})",
                        key_gen.key_id, target_slot_number, key_gen.slot_number, self.config.slot_delay
                    );
                    Ok(())
                }
                Err(e) => Err(e),
            }
        } else {
            Err(anyhow!("WebSocket not connected"))
        }
    }

    async fn handle_websocket_message(&self, message: &str) -> Result<()> {
        // Parse the incoming message
        let parsed: serde_json::Value = serde_json::from_str(message)
            .map_err(|e| anyhow!("Failed to parse WebSocket message: {}", e))?;

        // Check if this is a KeyManagement event
        let is_key_management_event = parsed
            .get("module")
            .and_then(|m| m.get("name"))
            .and_then(|n| n.as_str())
            .map(|name| name.contains("KeyManagement"))
            .unwrap_or(false);

        // Only process and log KeyManagement events
        if is_key_management_event {
            debug!("Received KeyManagement event: {}", message);
            debug!("Parsed JSON: {:#?}", parsed);

            // Try to parse as a rollup event first
            match serde_json::from_value::<RollupEvent>(parsed.clone()) {
                Ok(rollup_event) => {
                    debug!("Successfully parsed as RollupEvent");
                    if rollup_event.event_type == "event"
                        && rollup_event.key == "KeyManagement/KeyGenerated"
                    {
                        info!(
                            "Processing KeyGenerated rollup event for key hash: {} at slot: {}",
                            rollup_event.value.key_generated.key_hash,
                            rollup_event.value.key_generated.slot_number
                        );

                        // Process the rollup event directly
                        if let Err(e) = self
                            .process_rollup_key_generated_event(&rollup_event.value.key_generated)
                            .await
                        {
                            warn!("Failed to process rollup KeyGenerated event: {}", e);
                            return Err(e);
                        }
                    } else {
                        debug!(
                            "RollupEvent not a KeyManagement/KeyGenerated event: type={}, key={}",
                            rollup_event.event_type, rollup_event.key
                        );
                    }
                    return Ok(());
                }
                Err(e) => {
                    debug!("Failed to parse as RollupEvent: {}", e);
                }
            }

            // Handle different types of events from the rollup (old format)
            if let Some(method) = parsed.get("method").and_then(|v| v.as_str()) {
                match method {
                    "event_notification" => {
                        if let Some(params) = parsed.get("params") {
                            self.handle_event_notification(params).await?;
                        }
                    }
                    _ => {
                        info!("Received unknown WebSocket method: {}", method);
                    }
                }
            }
        } else {
            // Log other events at debug level only
        }

        Ok(())
    }

    async fn handle_event_notification(&self, params: &serde_json::Value) -> Result<()> {
        // Extract event details
        let event_type = params
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let slot_number = params.get("number").and_then(|v| v.as_u64());
        let event_value = params.get("value");

        // Handle specific KeyManagement event types
        match event_type {
            "KeyGenerated" => {
                if let Some(value) = event_value {
                    // Try to extract key details and decrypt
                    // Handle both direct structure and nested key_generated structure
                    let key_data = if let Some(key_generated) = value.get("key_generated") {
                        key_generated.as_object()
                    } else {
                        value.as_object()
                    };

                    if let Some(key_data) = key_data {
                        // Try to get key_id from multiple possible locations
                        let key_id = key_data
                            .get("key_id")
                            .or_else(|| key_data.get("key_hash"))
                            .and_then(|v| v.as_str());

                        if let (Some(key_id), Some(current_slot)) = (key_id, slot_number) {
                            // Calculate target slot for this key
                            let target_slot = current_slot + self.config.slot_delay;

                            // Process the key generation event
                            if let Err(e) = self
                                .process_key_generated_event(key_data, key_id, target_slot)
                                .await
                            {
                                warn!(
                                    "Failed to process KeyGenerated event for key {}: {}",
                                    key_id, e
                                );
                            }
                        }
                    }
                }
            }
            "KeyRequested" => {}
            _ => {}
        }

        Ok(())
    }

    async fn process_key_generated_event(
        &self,
        key_data: &serde_json::Map<String, serde_json::Value>,
        key_id: &str,
        target_slot: u64,
    ) -> Result<()> {
        debug!("Processing KeyGenerated event for key: {}", key_id);

        // Extract required fields from the event
        let ciphertext = key_data
            .get("ciphertext")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing ciphertext in KeyGenerated event"))?;

        let key_hash = key_data
            .get("key_hash")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Missing key_hash in KeyGenerated event"))?;

        let access_control_conditions = key_data
            .get("access_control_conditions")
            .ok_or_else(|| anyhow!("Missing access_control_conditions in KeyGenerated event"))?;

        // Create an EncryptedKeyData structure for decryption
        let encrypted_key_data = self.create_encrypted_key_data_from_event(
            key_id,
            ciphertext,
            key_hash,
            access_control_conditions,
        )?;

        debug!("Attempting to decrypt key using Lit Protocol");

        // Decrypt the key using Lit Protocol
        let decrypted_key_bytes = self.decrypt_key(&encrypted_key_data).await?;

        debug!(
            "Key decrypted successfully! Size: {} bytes",
            decrypted_key_bytes.len()
        );

        // Encode the decrypted key as base64 for transmission
        let decrypted_key_b64 = base64::prelude::BASE64_STANDARD.encode(&decrypted_key_bytes);

        // Send the decrypted key back to the rollup
        self.send_decrypted_key_to_rollup(key_id, &decrypted_key_b64, target_slot)
            .await?;

        debug!(
            "Successfully sent decrypted key {} to rollup at slot {}",
            key_id, target_slot
        );

        Ok(())
    }

    fn create_encrypted_key_data_from_event(
        &self,
        key_id: &str,
        ciphertext: &str,
        key_hash: &str,
        access_control_conditions: &serde_json::Value,
    ) -> Result<EncryptedKeyData> {
        // Convert access control conditions to the expected format
        let acc_conditions = if let Some(array) = access_control_conditions.as_array() {
            array.clone()
        } else {
            vec![access_control_conditions.clone()]
        };

        // Create the encrypted key data structure
        let encrypted_key_data = EncryptedKeyData {
            encrypted_data: ciphertext.to_string(),
            access_control_conditions: acc_conditions,
            algorithm: "AES-256-GCM".to_string(), // Default algorithm
            metadata: EncryptedKeyMetadata {
                id: key_id.to_string(),
                timestamp: chrono::Utc::now().to_rfc3339(),
                data_to_encrypt_hash: key_hash.to_string(),
                chain: self.config.chain.clone(),
                lit_format: LitFormatData {
                    ciphertext: ciphertext.to_string(),
                    data_to_encrypt_hash: key_hash.to_string(),
                    evm_contract_conditions: vec![], // Will be populated from access_control_conditions if needed
                    chain: self.config.chain.clone(),
                    data_type: "string".to_string(),
                },
                conditions_used: "evm".to_string(),
            },
        };

        Ok(encrypted_key_data)
    }

    async fn send_decrypted_key_to_rollup(
        &self,
        key_id: &str,
        decrypted_key_b64: &str,
        target_slot: u64,
    ) -> Result<()> {
        // Get a mutable reference to the sender and clone it to avoid holding the lock
        let sender_option = {
            let mut sender_guard = self.ws_sender.lock().unwrap();
            sender_guard.take()
        };

        if let Some(mut ws_sender) = sender_option {
            // Create the message to send to the rollup
            let key_response_message = serde_json::json!({
                "method": "submit_transaction",
                "params": {
                    "transaction": {
                        "key_response": {
                            "key_id": key_id,
                            "decrypted_key": decrypted_key_b64,
                            "slot_number": target_slot,
                            "timestamp": chrono::Utc::now().to_rfc3339()
                        }
                    }
                }
            });

            let message_text = serde_json::to_string(&key_response_message)
                .map_err(|e| anyhow!("Failed to serialize key response message: {}", e))?;

            let result = ws_sender
                .send(Message::Text(message_text))
                .await
                .map_err(|e| anyhow!("Failed to send WebSocket message: {}", e));

            // Put the sender back
            {
                let mut sender_guard = self.ws_sender.lock().unwrap();
                *sender_guard = Some(ws_sender);
            }

            match result {
                Ok(_) => {
                    info!(
                        "Successfully sent decrypted key {} to rollup at slot {}",
                        key_id, target_slot
                    );
                    Ok(())
                }
                Err(e) => Err(e),
            }
        } else {
            let error_msg = "WebSocket not connected - cannot send decrypted key to rollup";
            Err(anyhow!(error_msg))
        }
    }

    #[allow(dead_code)]
    pub fn get_cache_stats(&self) -> (usize, Vec<String>) {
        let cached_keys = self.key_cache.len();
        let key_ids: Vec<String> = self
            .key_cache
            .iter()
            .map(|entry| entry.key().clone())
            .collect();
        (cached_keys, key_ids)
    }

    async fn process_rollup_key_generated_event(
        &self,
        key_event: &KeyGeneratedEvent,
    ) -> Result<()> {
        info!(
            "=== STARTING DECRYPTION PROCESS for key hash: {} ===",
            key_event.key_hash
        );
        debug!(
            "Processing rollup KeyGenerated event for key hash: {}",
            key_event.key_hash
        );

        // Convert byte arrays to the expected format
        let ciphertext_base64 = base64::prelude::BASE64_STANDARD.encode(&key_event.ciphertext);
        let access_control_conditions_str =
            String::from_utf8(key_event.access_control_conditions.clone())
                .map_err(|e| anyhow!("Failed to decode access control conditions: {}", e))?;

        // Parse the access control conditions JSON
        let access_control_conditions: serde_json::Value =
            serde_json::from_str(&access_control_conditions_str)
                .map_err(|e| anyhow!("Failed to parse access control conditions JSON: {}", e))?;

        // Create an EncryptedKeyData structure for decryption
        // Note: key_event.key_hash is now the data_to_encrypt_hash from Lit Protocol
        let encrypted_key_data = self.create_encrypted_key_data_from_rollup_event(
            &key_event.key_hash,
            &ciphertext_base64,
            &key_event.key_hash, // This is now the actual data_to_encrypt_hash, not an MD5 hash
            &access_control_conditions,
        )?;

        debug!("Attempting to decrypt key using Lit Protocol");

        // Add timeout to the decryption to prevent hanging
        let decrypt_future = self.decrypt_key(&encrypted_key_data);
        let decrypted_key_bytes = match tokio::time::timeout(
            std::time::Duration::from_secs(30),
            decrypt_future,
        )
        .await
        {
            Ok(result) => match result {
                Ok(bytes) => {
                    debug!("Decryption successful! Got {} bytes", bytes.len());
                    bytes
                }
                Err(e) => {
                    return Err(anyhow!("Lit Protocol decryption failed: {}", e));
                }
            },
            Err(_) => {
                return Err(anyhow!("Decryption timed out - this may indicate access control conditions are not met or Lit nodes are unresponsive"));
            }
        };

        info!("Attempting to decrypt key using Lit Protocol");

        // Add timeout to the decryption to prevent hanging
        let decrypt_future = self.decrypt_key(&encrypted_key_data);
        let decrypted_key_bytes = match tokio::time::timeout(
            std::time::Duration::from_secs(30),
            decrypt_future,
        )
        .await
        {
            Ok(result) => match result {
                Ok(bytes) => {
                    info!("Decryption successful! Got {} bytes", bytes.len());
                    bytes
                }
                Err(e) => {
                    return Err(anyhow!("Lit Protocol decryption failed: {}", e));
                }
            },
            Err(_) => {
                return Err(anyhow!("Decryption timed out - this may indicate access control conditions are not met or Lit nodes are unresponsive"));
            }
        };

        info!(
            "Key decrypted successfully! Size: {} bytes",
            decrypted_key_bytes.len()
        );

        // Cache the decrypted key for later retrieval
        self.key_cache
            .insert(key_event.key_hash.clone(), encrypted_key_data);

        info!(
            "Successfully processed and cached rollup KeyGenerated event for key {} ({} bytes decrypted)",
            key_event.key_hash,
            decrypted_key_bytes.len()
        );

        Ok(())
    }

    fn create_encrypted_key_data_from_rollup_event(
        &self,
        key_id: &str,
        ciphertext: &str,
        data_to_encrypt_hash: &str,
        access_control_conditions: &serde_json::Value,
    ) -> Result<EncryptedKeyData> {
        // Parse the access control conditions to determine chain, but preserve original JSON structure
        // This matches the test behavior which uses original conditions directly
        let condition_chain = if let Ok(evm_conditions) =
            serde_json::from_value::<Vec<EvmContractCondition>>(access_control_conditions.clone())
        {
            if !evm_conditions.is_empty() {
                evm_conditions[0].chain.clone()
            } else {
                return Err(anyhow!("No valid EVM contract conditions found"));
            }
        } else if let Ok(simple_conditions) =
            serde_json::from_value::<Vec<AccessControlCondition>>(access_control_conditions.clone())
        {
            if !simple_conditions.is_empty() {
                simple_conditions[0].chain.clone()
            } else {
                return Err(anyhow!("No valid access control conditions found"));
            }
        } else {
            return Err(anyhow!(
                "Failed to parse access control conditions as either EVM or simple format"
            ));
        };

        // Use the original access control conditions directly (like the test does)
        let conditions_for_storage = if let Some(array) = access_control_conditions.as_array() {
            array.clone()
        } else {
            vec![access_control_conditions.clone()]
        };

        // Create the encrypted key data structure
        let encrypted_key_data = EncryptedKeyData {
            encrypted_data: ciphertext.to_string(),
            access_control_conditions: conditions_for_storage.clone(),
            algorithm: "AES-256-GCM".to_string(), // Default algorithm based on key_type from rollup
            metadata: EncryptedKeyMetadata {
                id: key_id.to_string(),
                timestamp: chrono::Utc::now().to_rfc3339(),
                data_to_encrypt_hash: data_to_encrypt_hash.to_string(),
                chain: condition_chain.to_string(),
                lit_format: LitFormatData {
                    ciphertext: ciphertext.to_string(),
                    data_to_encrypt_hash: data_to_encrypt_hash.to_string(),
                    evm_contract_conditions: conditions_for_storage.clone(),
                    chain: condition_chain.to_string(),
                    data_type: "string".to_string(),
                },
                conditions_used: "auto".to_string(),
            },
        };

        Ok(encrypted_key_data)
    }

    #[allow(dead_code)]
    pub fn clear_cache(&self) {
        self.key_cache.clear();
    }

    #[allow(dead_code)]
    pub async fn disconnect(&self) -> Result<()> {
        info!("Disconnecting Key Retrieval Service");

        self.connected
            .store(false, std::sync::atomic::Ordering::SeqCst);
        self.key_cache.clear();

        // Clear the Lit client
        {
            let mut client_lock = self.lit_client.lock().unwrap();
            *client_lock = None;
        }

        // Clear the WebSocket sender
        {
            let mut sender_lock = self.ws_sender.lock().unwrap();
            *sender_lock = None;
        }

        Ok(())
    }
}

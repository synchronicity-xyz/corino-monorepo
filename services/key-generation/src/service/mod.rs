use crate::adapters::*;
use crate::config::Config;
use crate::rollup::RollupClient;
use anyhow::Result;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{interval, MissedTickBehavior};
use uuid::Uuid;

/// Messages for coordinating service operations via channels.
///
/// This enum defines the different types of operations that can be requested
/// from the service through the message-driven architecture.
#[derive(Debug, Clone)]
pub enum ServiceMessage {
    /// Generate a new key immediately using the configured adapters
    GenerateKey,
    /// Request graceful shutdown of the service and all tasks
    Shutdown,
}

/// Result of processing a service message.
///
/// Contains the outcome of executing a service operation, including
/// success messages, errors, and health status reports.
#[derive(Debug)]
pub enum MessageResult {
    /// Operation completed successfully with a description
    Success(String),
    /// Operation failed with an error message
    Error(String),
}

/// Core key generation service with message-driven architecture.
///
/// This service coordinates periodic key generation using a channels-based approach
/// for robust operation. It manages multiple adapters for key generation, access control,
/// storage, and broadcasting, providing a complete key management solution.
///
/// # Architecture
///
/// The service uses message passing via `mpsc::channel` to coordinate between:
/// - Timer task that sends periodic `GenerateKey` messages
/// - Message processing loop that executes operations
/// - HTTP server for REST API access
///
/// # Example
///
/// ```rust,no_run
/// use key_generation_rust::{config::Config, service::KeyGenerationService};
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let config = Config::from_env()?;
/// let mut service = KeyGenerationService::new(config).await?;
/// service.start().await?;
/// // Service runs until stopped
/// service.stop().await?;
/// # Ok(())
/// # }
/// ```
pub struct KeyGenerationService {
    config: Config,
    generation_adapter: Box<dyn GenerationAdapter>,
    access_control_adapter: Box<dyn AccessControlAdapter>,
    storage_adapter: Arc<dyn StorageAdapter>,
    broadcast_adapter: Box<dyn BroadcastAdapter>,

    // Rollup client
    rollup_client: Option<RollupClient>,

    // Service state
    is_running: Arc<Mutex<bool>>,
    is_processing: Arc<Mutex<bool>>,
    original_keys: Arc<Mutex<HashMap<Uuid, GeneratedKey>>>, // Cache of original keys

    // Message handling
    message_receiver: Option<mpsc::Receiver<ServiceMessage>>,
    message_sender: mpsc::Sender<ServiceMessage>,

    // Task handles
    http_server_handle: Option<tokio::task::JoinHandle<Result<()>>>,
    timer_handle: Option<tokio::task::JoinHandle<()>>,
    message_loop_handle: Option<tokio::task::JoinHandle<()>>,
}

impl KeyGenerationService {
    /// Create a new key generation service with the provided configuration.
    ///
    /// This initializes all adapters based on the configuration and sets up
    /// the message channel for coordinating operations. All adapters are
    /// initialized and health-checked during construction.
    ///
    /// # Arguments
    ///
    /// * `config` - Service configuration including adapter types and settings
    ///
    /// # Returns
    ///
    /// Returns a configured service ready to start, or an error if adapter
    /// initialization fails.
    ///
    /// # Errors
    ///
    /// - `AdapterError::Configuration` if adapter creation or initialization fails
    /// - `AdapterError::HealthCheck` if initial health checks fail
    pub async fn new(config: Config) -> Result<Self, AdapterError> {
        // Create message channel
        let (message_sender, message_receiver) = mpsc::channel::<ServiceMessage>(100);

        // Create adapters
        tracing::info!("Creating adapters:");
        tracing::info!("  Generation: {}", config.generation_adapter);
        tracing::info!("  Access Control: {}", config.access_control_adapter);
        tracing::info!("  Storage: {}", config.storage_adapter);
        tracing::info!("  Broadcast: {}", config.broadcast_adapter);

        let mut generation_adapter =
            create_generation_adapter(&config.generation_adapter, &config)?;
        let mut access_control_adapter =
            create_access_control_adapter(&config.access_control_adapter, &config)?;
        let mut storage_adapter_boxed = create_storage_adapter(&config.storage_adapter, &config)?;
        let mut broadcast_adapter = create_broadcast_adapter(&config.broadcast_adapter, &config)?;

        // Initialize all adapters
        generation_adapter.initialize().await?;
        access_control_adapter.initialize().await?;
        storage_adapter_boxed.initialize().await?;
        broadcast_adapter.initialize().await?;

        // Convert storage adapter to Arc for sharing with HTTP layer
        let storage_adapter: Arc<dyn StorageAdapter> = Arc::from(storage_adapter_boxed);

        tracing::info!(
            "Initialized adapters: generation={}, access_control={}, storage={}, broadcast={}",
            generation_adapter.name(),
            access_control_adapter.name(),
            storage_adapter.name(),
            broadcast_adapter.name()
        );

        // Initialize rollup client if configured
        tracing::info!(
            "🔍 DEBUG: Checking rollup configuration - enable_rollup_transactions: {}",
            config.enable_rollup_transactions
        );
        tracing::info!(
            "🔍 DEBUG: Rollup URL: {:?}, Private Key present: {}",
            config.rollup_url,
            config.rollup_private_key.is_some()
        );

        let rollup_client = if config.enable_rollup_transactions {
            if let (Some(rollup_url), Some(private_key)) =
                (&config.rollup_url, &config.rollup_private_key)
            {
                tracing::info!("✅ Initializing rollup client for URL: {}", rollup_url);
                Some(RollupClient::new(rollup_url.clone(), private_key.clone()))
            } else {
                tracing::warn!(
                    "❌ Rollup transactions enabled but missing ROLLUP_URL or ROLLUP_PRIVATE_KEY"
                );
                None
            }
        } else {
            tracing::info!("❌ Rollup transactions disabled in configuration");
            None
        };

        tracing::debug!(
            "Service created with rollup_client: {}",
            rollup_client.is_some()
        );

        Ok(Self {
            config,
            generation_adapter,
            access_control_adapter,
            storage_adapter,
            broadcast_adapter,
            rollup_client,
            is_running: Arc::new(Mutex::new(false)),
            is_processing: Arc::new(Mutex::new(false)),
            original_keys: Arc::new(Mutex::new(HashMap::new())),
            message_receiver: Some(message_receiver),
            message_sender,
            http_server_handle: None,
            timer_handle: None,
            message_loop_handle: None,
        })
    }

    /// Start the key generation service and all background tasks.
    ///
    /// This method:
    /// 1. Performs health checks on all adapters
    /// 2. Starts the HTTP server (if enabled)
    /// 3. Generates an initial key immediately
    /// 4. Starts the periodic key generation timer
    /// 5. Begins the message processing loop
    ///
    /// The service will run until `stop()` is called or a shutdown signal is received.
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` if the service starts successfully, or an error if
    /// startup fails.
    ///
    /// # Errors
    ///
    /// - `AdapterError::Configuration` if the service is already running
    /// - `AdapterError::HealthCheck` if adapter health checks fail
    /// - Various adapter errors if initial key generation fails
    pub async fn start(&mut self) -> Result<(), AdapterError> {
        {
            let mut running = self.is_running.lock().map_err(|_| {
                AdapterError::Configuration("Failed to lock running state".to_string())
            })?;

            if *running {
                return Err(AdapterError::Configuration(
                    "Service is already running".to_string(),
                ));
            }

            *running = true;
        }

        tracing::info!("Starting Key Generation Service...");

        // Perform health checks on all adapters
        self.health_check_all_adapters().await?;

        // Start HTTP server if enabled
        if self.config.enable_http_server {
            self.start_http_server().await?;
        }

        // Generate first key immediately
        self.generate_and_process_key().await?;

        // Start the key generation timer
        let interval_duration = self.config.get_generation_interval();
        let timer_sender = self.message_sender.clone();
        let timer_running_flag = self.is_running.clone();

        let timer_handle = tokio::spawn(timer_task(
            timer_sender,
            interval_duration,
            timer_running_flag,
        ));
        self.timer_handle = Some(timer_handle);

        // Start the message processing loop
        self.start_message_processing_loop().await;

        tracing::info!("Key Generation Service started successfully");
        Ok(())
    }

    /// Start the key generation service with a pre-bound TcpListener.
    ///
    /// This method is primarily intended for testing scenarios where dynamic
    /// port allocation is needed (port 0). It performs the same initialization
    /// as `start()` but uses the provided listener instead of creating one.
    ///
    /// # Arguments
    ///
    /// * `listener` - A pre-bound TcpListener to use for the HTTP server
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` if the service starts successfully, or an error if
    /// startup fails.
    ///
    /// # Errors
    ///
    /// - `AdapterError::Configuration` if the service is already running
    /// - `AdapterError::HealthCheck` if adapter health checks fail
    /// - Various adapter errors if initial key generation fails
    pub async fn start_with_listener(
        &mut self,
        listener: tokio::net::TcpListener,
    ) -> Result<(), AdapterError> {
        {
            let mut running = self.is_running.lock().map_err(|_| {
                AdapterError::Configuration("Failed to lock running state".to_string())
            })?;

            if *running {
                return Err(AdapterError::Configuration(
                    "Service is already running".to_string(),
                ));
            }

            *running = true;
        }

        tracing::info!("Starting Key Generation Service with provided listener...");

        // Perform health checks on all adapters
        self.health_check_all_adapters().await?;

        // Start HTTP server with provided listener if enabled
        if self.config.enable_http_server {
            self.start_http_server_with_listener(listener).await?;
        }

        // Generate first key immediately
        self.generate_and_process_key().await?;

        // Start the key generation timer
        let interval_duration = self.config.get_generation_interval();
        let timer_sender = self.message_sender.clone();
        let timer_running_flag = self.is_running.clone();

        let timer_handle = tokio::spawn(timer_task(
            timer_sender,
            interval_duration,
            timer_running_flag,
        ));
        self.timer_handle = Some(timer_handle);

        // Start the message processing loop
        self.start_message_processing_loop().await;

        tracing::info!("Key Generation Service started successfully");
        Ok(())
    }

    /// Send a message to the service's message processing loop.
    ///
    /// This method is primarily intended for testing scenarios where external
    /// control over service operations is needed (e.g., triggering key generation).
    ///
    /// # Arguments
    ///
    /// * `msg` - The service message to send
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` if the message was sent successfully.
    ///
    /// # Errors
    ///
    /// - `AdapterError::Configuration` if the message channel is closed
    pub async fn send_message(&self, msg: ServiceMessage) -> Result<(), AdapterError> {
        self.message_sender
            .send(msg)
            .await
            .map_err(|e| AdapterError::Configuration(format!("Failed to send message: {}", e)))
    }

    /// Stop the key generation service and clean up all resources.
    ///
    /// This method:
    /// 1. Sends a shutdown message to the message processing loop
    /// 2. Sets the running flag to false to stop the timer task
    /// 3. Waits for the timer task to complete
    /// 4. Stops the HTTP server (if running)
    /// 5. Performs cleanup operations
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` if the service stops successfully, or an error if
    /// cleanup operations fail.
    ///
    /// # Errors
    ///
    /// - `AdapterError::Configuration` if there are issues with state management
    pub async fn stop(&mut self) -> Result<(), AdapterError> {
        tracing::info!("Stopping Key Generation Service...");

        // Send shutdown message to processing loop
        if self
            .message_sender
            .send(ServiceMessage::Shutdown)
            .await
            .is_err()
        {
            tracing::warn!("Failed to send shutdown message - channel may be closed");
        }

        {
            let mut running = self.is_running.lock().map_err(|_| {
                AdapterError::Configuration("Failed to lock running state".to_string())
            })?;
            *running = false;
        }

        // Stop timer task
        if let Some(handle) = self.timer_handle.take() {
            handle.abort();
            tracing::info!("Timer task stopped");
        }

        // Stop HTTP server if running
        if let Some(handle) = self.http_server_handle.take() {
            handle.abort();
            tracing::info!("HTTP server stopped");
        }

        // Wait for any ongoing processing to complete
        while *self.is_processing.lock().unwrap() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        tracing::info!("Key Generation Service stopped successfully");
        Ok(())
    }

    /// Perform health checks on all configured adapters.
    ///
    /// This method tests connectivity and functionality of each adapter
    /// to ensure the service can operate correctly. Health checks are
    /// performed in sequence and any failure will stop the process.
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` if all adapters pass health checks.
    ///
    /// # Errors
    ///
    /// Returns `AdapterError::HealthCheck` if any adapter fails its health check.
    async fn health_check_all_adapters(&self) -> Result<(), AdapterError> {
        tracing::info!("Performing health checks on all adapters...");

        // Check generation adapter
        self.generation_adapter.health_check().await.map_err(|e| {
            AdapterError::HealthCheck(format!("Generation adapter health check failed: {}", e))
        })?;

        // Check access control adapter
        self.access_control_adapter
            .health_check()
            .await
            .map_err(|e| {
                AdapterError::HealthCheck(format!(
                    "Access control adapter health check failed: {}",
                    e
                ))
            })?;

        // Check storage adapter
        self.storage_adapter.health_check().await.map_err(|e| {
            AdapterError::HealthCheck(format!("Storage adapter health check failed: {}", e))
        })?;

        // Check broadcast adapter
        self.broadcast_adapter.health_check().await.map_err(|e| {
            AdapterError::HealthCheck(format!("Broadcast adapter health check failed: {}", e))
        })?;

        tracing::info!("All adapter health checks passed");
        Ok(())
    }

    async fn start_http_server(&mut self) -> Result<(), AdapterError> {
        use crate::http::create_http_server;

        let app = create_http_server(
            self.original_keys.clone(),
            self.storage_adapter.clone(),
            self.message_sender.clone(),
        );

        let port = self.config.http_port;
        let addr = format!("0.0.0.0:{}", port);

        tracing::info!("Starting HTTP server on {}", addr);

        let listener = tokio::net::TcpListener::bind(&addr).await.map_err(|e| {
            AdapterError::Configuration(format!("Failed to bind HTTP server: {}", e))
        })?;

        let handle = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .map_err(|e| anyhow::anyhow!("HTTP server error: {}", e))
        });

        self.http_server_handle = Some(handle);
        tracing::info!("HTTP server started on port {}", port);

        Ok(())
    }

    async fn start_http_server_with_listener(
        &mut self,
        listener: tokio::net::TcpListener,
    ) -> Result<(), AdapterError> {
        use crate::http::create_http_server;

        let app = create_http_server(
            self.original_keys.clone(),
            self.storage_adapter.clone(),
            self.message_sender.clone(),
        );

        let addr = listener.local_addr().map_err(|e| {
            AdapterError::Configuration(format!("Failed to get listener address: {}", e))
        })?;

        tracing::info!("Starting HTTP server on {}", addr);

        let handle = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .map_err(|e| anyhow::anyhow!("HTTP server error: {}", e))
        });

        self.http_server_handle = Some(handle);
        tracing::info!("HTTP server started on {}", addr);

        Ok(())
    }

    async fn start_message_processing_loop(&mut self) {
        tracing::info!("Starting message processing loop");

        // Take ownership of the receiver
        let mut message_receiver = self.message_receiver.take().unwrap();

        loop {
            tokio::select! {
                // Process incoming messages
                message = message_receiver.recv() => {
                    match message {
                        Some(msg) => {
                            let result = self.process_message(msg).await;
                            match result {
                                MessageResult::Success(info) => {
                                    tracing::debug!("Message processed successfully: {}", info);

                                    // Check if we should shutdown after processing shutdown message
                                    if info.contains("Shutdown initiated") {
                                        break;
                                    }
                                }
                                MessageResult::Error(error) => {
                                    tracing::error!("Message processing failed: {}", error);
                                }
                            }
                        }
                        None => {
                            tracing::info!("Message channel closed, stopping processing loop");
                            break;
                        }
                    }
                }

                // Handle shutdown signals
                _ = tokio::signal::ctrl_c() => {
                    tracing::info!("Received shutdown signal");
                    let _ = self.message_sender.send(ServiceMessage::Shutdown).await;
                }
            }
        }

        tracing::info!("Message processing loop stopped");
    }

    async fn process_message(&mut self, message: ServiceMessage) -> MessageResult {
        match message {
            ServiceMessage::GenerateKey => {
                // Check if already processing to avoid overlapping generations
                if *self.is_processing.lock().unwrap() {
                    tracing::warn!(
                        "Skipping key generation - previous generation still in progress"
                    );
                    return MessageResult::Success(
                        "Key generation skipped - already processing".to_string(),
                    );
                }

                match self.generate_and_process_key().await {
                    Ok(()) => MessageResult::Success("Key generated successfully".to_string()),
                    Err(e) => MessageResult::Error(format!("Key generation failed: {}", e)),
                }
            }

            ServiceMessage::Shutdown => {
                tracing::info!("Shutdown message received");
                {
                    let mut running = self.is_running.lock().unwrap();
                    *running = false;
                }

                // The message loop will exit when the channel closes
                MessageResult::Success("Shutdown initiated".to_string())
            }
        }
    }

    async fn generate_and_process_key(&self) -> Result<(), AdapterError> {
        Self::generate_and_process_key_static(
            self.generation_adapter.as_ref(),
            self.access_control_adapter.as_ref(),
            self.storage_adapter.as_ref(),
            self.broadcast_adapter.as_ref(),
            self.rollup_client.as_ref(),
            self.original_keys.clone(),
            self.is_processing.clone(),
            self.config.http_port,
        )
        .await
    }

    async fn generate_and_process_key_static(
        generation_adapter: &dyn GenerationAdapter,
        access_control_adapter: &dyn AccessControlAdapter,
        storage_adapter: &dyn StorageAdapter,
        broadcast_adapter: &dyn BroadcastAdapter,
        rollup_client: Option<&RollupClient>,
        original_keys: Arc<Mutex<HashMap<Uuid, GeneratedKey>>>,
        is_processing: Arc<Mutex<bool>>,
        _http_port: u16,
    ) -> Result<(), AdapterError> {
        // Set processing flag
        {
            let mut processing = is_processing.lock().unwrap();
            if *processing {
                return Ok(()); // Already processing
            }
            *processing = true;
        }

        let result = async {
            tracing::info!("Starting key generation cycle");

            // Step 1: Generate key
            let algorithm = generation_adapter.supported_algorithms()[0].clone(); // Use first supported algorithm
            let generated_key = generation_adapter.generate_key(&algorithm, None).await?;

            tracing::info!(
                "Generated key: id={}, algorithm={}",
                generated_key.id,
                generated_key.algorithm
            );

            // Step 2: Validate key
            if !generation_adapter.validate_key(&generated_key).await? {
                return Err(AdapterError::Validation(
                    "Generated key failed validation".to_string(),
                ));
            }

            // Step 3: Cache original key
            {
                let mut cache = original_keys.lock().unwrap();
                cache.insert(generated_key.id, generated_key.clone());
            }

            // Step 4: Encrypt key with access control
            let encrypted_key = access_control_adapter
                .encrypt_key(&generated_key, None)
                .await?;

            tracing::info!(
                "Encrypted key: id={}, network={}",
                encrypted_key.id,
                encrypted_key.lit_network
            );

            // Step 5: Store encrypted key
            storage_adapter.store(&encrypted_key).await?;

            tracing::info!("Stored encrypted key: id={}", encrypted_key.id);

            // Step 6: Send to rollup if configured, otherwise broadcast
            if let Some(client) = rollup_client {
                tracing::debug!("Rollup client found, sending transaction to rollup");
                // Send transaction to rollup
                // Use the actual data_to_encrypt_hash from Lit Protocol instead of MD5 hash
                let data_to_encrypt_hash = encrypted_key
                    .metadata
                    .get("data_to_encrypt_hash")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        AdapterError::Encryption(
                            "Missing data_to_encrypt_hash in encrypted key metadata".to_string(),
                        )
                    })?;
                let access_conditions = serde_json::to_string(
                    &encrypted_key.access_control_conditions,
                )
                .map_err(|e| {
                    AdapterError::Encryption(format!(
                        "Failed to serialize access conditions: {}",
                        e
                    ))
                })?;

                tracing::debug!(
                    "Prepared rollup transaction data: algorithm={}, data_to_encrypt_hash={}",
                    encrypted_key.algorithm,
                    data_to_encrypt_hash
                );
                match client
                    .send_key_generation_transaction(
                        &encrypted_key.algorithm,
                        data_to_encrypt_hash,
                        &encrypted_key.encrypted_data,
                        &access_conditions,
                    )
                    .await
                {
                    Ok(response) => {
                        tracing::info!(
                            "Successfully sent key generation transaction to rollup: {:?}",
                            response
                        );
                    }
                    Err(e) => {
                        tracing::error!("Failed to send transaction to rollup: {}", e);
                        // Continue with broadcast as fallback
                        let broadcast_event = BroadcastEvent {
                            event_type: "key_available".to_string(),
                            key_id: encrypted_key.id,
                            timestamp: Utc::now(),
                            metadata: Some(BroadcastMetadata {
                                algorithm: encrypted_key.algorithm.clone(),
                                storage_location: None,
                                http_endpoint: Some(format!(
                                    "http://localhost:3000/keys/{}",
                                    encrypted_key.id
                                )),
                                adapters: AdapterInfo {
                                    generation: generation_adapter.name().to_string(),
                                    access_control: access_control_adapter.name().to_string(),
                                    storage: storage_adapter.name().to_string(),
                                    broadcast: broadcast_adapter.name().to_string(),
                                },
                            }),
                        };
                        broadcast_adapter.broadcast(&broadcast_event).await?;
                        tracing::info!(
                            "Broadcasted key availability as fallback: id={}",
                            encrypted_key.id
                        );
                    }
                }
            } else {
                // Original broadcast behavior
                let broadcast_event = BroadcastEvent {
                    event_type: "key_available".to_string(),
                    key_id: encrypted_key.id,
                    timestamp: Utc::now(),
                    metadata: Some(BroadcastMetadata {
                        algorithm: encrypted_key.algorithm.clone(),
                        storage_location: None,
                        http_endpoint: Some(format!(
                            "http://localhost:3000/keys/{}",
                            encrypted_key.id
                        )),
                        adapters: AdapterInfo {
                            generation: generation_adapter.name().to_string(),
                            access_control: access_control_adapter.name().to_string(),
                            storage: storage_adapter.name().to_string(),
                            broadcast: broadcast_adapter.name().to_string(),
                        },
                    }),
                };
                broadcast_adapter.broadcast(&broadcast_event).await?;
                tracing::info!("Broadcasted key availability: id={}", encrypted_key.id);
            }
            tracing::info!("Key generation cycle completed successfully");

            Ok(())
        }
        .await;

        // Clear processing flag
        {
            let mut processing = is_processing.lock().unwrap();
            *processing = false;
        }

        result
    }
}

/// Timer task that sends periodic GenerateKey messages
async fn timer_task(
    sender: mpsc::Sender<ServiceMessage>,
    interval_duration: Duration,
    is_running: Arc<Mutex<bool>>,
) {
    tracing::info!(
        "Starting key generation timer with interval: {:?}",
        interval_duration
    );

    let mut timer = interval(interval_duration);
    timer.set_missed_tick_behavior(MissedTickBehavior::Skip);

    // Skip the first tick since it fires immediately
    timer.tick().await;

    loop {
        // Check if service is still running
        if !*is_running.lock().unwrap() {
            tracing::info!("Timer stopping - service is no longer running");
            break;
        }

        // Wait for next tick
        timer.tick().await;

        // Send key generation message
        if sender.send(ServiceMessage::GenerateKey).await.is_err() {
            tracing::warn!("Timer stopping - service channel closed");
            break;
        }

        tracing::debug!("Timer sent GenerateKey message");
    }

    tracing::info!("Key generation timer stopped");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{
        AccessControlAdapter, AdapterError, BaseAdapter, BroadcastAdapter, BroadcastEvent,
        EncryptedKey, GeneratedKey, GenerationAdapter, StorageAdapter,
    };
    use crate::config::Config;
    use async_trait::async_trait;
    use std::env;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::mpsc;
    use tokio::time::timeout;

    // Mock adapters for testing
    struct MockGenerationAdapter {
        name: String,
        call_count: Arc<AtomicUsize>,
        should_fail: bool,
    }

    impl MockGenerationAdapter {
        fn new(name: &str, should_fail: bool) -> Self {
            Self {
                name: name.to_string(),
                call_count: Arc::new(AtomicUsize::new(0)),
                should_fail,
            }
        }

        fn get_call_count(&self) -> usize {
            self.call_count.load(Ordering::Relaxed)
        }
    }

    #[async_trait]
    impl BaseAdapter for MockGenerationAdapter {
        fn name(&self) -> &str {
            &self.name
        }

        async fn initialize(&mut self) -> Result<(), AdapterError> {
            if self.should_fail {
                Err(AdapterError::Configuration(
                    "Mock initialization failure".to_string(),
                ))
            } else {
                Ok(())
            }
        }

        async fn health_check(&self) -> Result<(), AdapterError> {
            if self.should_fail {
                Err(AdapterError::HealthCheck(
                    "Mock health check failure".to_string(),
                ))
            } else {
                Ok(())
            }
        }
    }

    #[async_trait]
    impl GenerationAdapter for MockGenerationAdapter {
        async fn generate_key(
            &self,
            algorithm: &str,
            _options: Option<HashMap<String, serde_json::Value>>,
        ) -> Result<GeneratedKey, AdapterError> {
            self.call_count.fetch_add(1, Ordering::Relaxed);

            if self.should_fail {
                return Err(AdapterError::Generation(
                    "Mock generation failure".to_string(),
                ));
            }

            Ok(GeneratedKey {
                id: Uuid::new_v4(),
                algorithm: algorithm.to_string(),
                key: "mock-key-data".to_string(),
                size: Some(256),
                public_key: Some("mock-public-key".to_string()),
                private_key: Some("mock-private-key".to_string()),
                metadata: HashMap::new(),
                created_at: Utc::now(),
            })
        }

        async fn validate_key(&self, _key: &GeneratedKey) -> Result<bool, AdapterError> {
            Ok(!self.should_fail)
        }

        fn supported_algorithms(&self) -> Vec<String> {
            vec!["aes256".to_string(), "rsa2048".to_string()]
        }
    }

    // Simple mock adapters
    struct MockAccessControlAdapter {
        name: String,
        should_fail: bool,
    }

    impl MockAccessControlAdapter {
        fn new(name: &str, should_fail: bool) -> Self {
            Self {
                name: name.to_string(),
                should_fail,
            }
        }
    }

    #[async_trait]
    impl BaseAdapter for MockAccessControlAdapter {
        fn name(&self) -> &str {
            &self.name
        }
        async fn initialize(&mut self) -> Result<(), AdapterError> {
            if self.should_fail {
                Err(AdapterError::Configuration(
                    "Mock AC init failure".to_string(),
                ))
            } else {
                Ok(())
            }
        }
        async fn health_check(&self) -> Result<(), AdapterError> {
            Ok(())
        }
    }

    #[async_trait]
    impl AccessControlAdapter for MockAccessControlAdapter {
        async fn encrypt_key(
            &self,
            key: &GeneratedKey,
            _conditions: Option<serde_json::Value>,
        ) -> Result<EncryptedKey, AdapterError> {
            if self.should_fail {
                return Err(AdapterError::Encryption(
                    "Mock encryption failure".to_string(),
                ));
            }

            Ok(EncryptedKey {
                id: key.id,
                encrypted_data: "mock-encrypted-data".to_string(),
                access_control_conditions: serde_json::json!({}),
                lit_network: "mock-network".to_string(),
                algorithm: key.algorithm.clone(),
                metadata: key.metadata.clone(),
                created_at: key.created_at,
            })
        }
    }

    struct MockStorageAdapter {
        name: String,
        should_fail: bool,
        stored_keys: Arc<Mutex<Vec<EncryptedKey>>>,
    }

    impl MockStorageAdapter {
        fn new(name: &str, should_fail: bool) -> Self {
            Self {
                name: name.to_string(),
                should_fail,
                stored_keys: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn get_stored_count(&self) -> usize {
            self.stored_keys.lock().unwrap().len()
        }
    }

    #[async_trait]
    impl BaseAdapter for MockStorageAdapter {
        fn name(&self) -> &str {
            &self.name
        }
        async fn initialize(&mut self) -> Result<(), AdapterError> {
            Ok(())
        }
        async fn health_check(&self) -> Result<(), AdapterError> {
            Ok(())
        }
    }

    #[async_trait]
    impl StorageAdapter for MockStorageAdapter {
        async fn store(&self, key: &EncryptedKey) -> Result<(), AdapterError> {
            if self.should_fail {
                return Err(AdapterError::Storage("Mock storage failure".to_string()));
            }

            self.stored_keys.lock().unwrap().push(key.clone());
            Ok(())
        }

        async fn retrieve(&self, _key_id: &Uuid) -> Result<Option<EncryptedKey>, AdapterError> {
            Ok(None)
        }

        async fn list(
            &self,
            _offset: Option<usize>,
            _limit: Option<usize>,
        ) -> Result<Vec<EncryptedKey>, AdapterError> {
            Ok(vec![])
        }

        async fn delete(&self, _key_id: &Uuid) -> Result<bool, AdapterError> {
            Ok(false)
        }
    }

    struct MockBroadcastAdapter {
        name: String,
        should_fail: bool,
        broadcast_count: Arc<AtomicUsize>,
    }

    impl MockBroadcastAdapter {
        fn new(name: &str, should_fail: bool) -> Self {
            Self {
                name: name.to_string(),
                should_fail,
                broadcast_count: Arc::new(AtomicUsize::new(0)),
            }
        }

        fn get_broadcast_count(&self) -> usize {
            self.broadcast_count.load(Ordering::Relaxed)
        }
    }

    #[async_trait]
    impl BaseAdapter for MockBroadcastAdapter {
        fn name(&self) -> &str {
            &self.name
        }
        async fn initialize(&mut self) -> Result<(), AdapterError> {
            Ok(())
        }
        async fn health_check(&self) -> Result<(), AdapterError> {
            Ok(())
        }
    }

    #[async_trait]
    impl BroadcastAdapter for MockBroadcastAdapter {
        async fn broadcast(&self, _event: &BroadcastEvent) -> Result<(), AdapterError> {
            if self.should_fail {
                return Err(AdapterError::Broadcast(
                    "Mock broadcast failure".to_string(),
                ));
            }

            self.broadcast_count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }

        async fn add_subscriber(&self, _endpoint: &str) -> Result<(), AdapterError> {
            Ok(())
        }

        async fn remove_subscriber(&self, _endpoint: &str) -> Result<(), AdapterError> {
            Ok(())
        }

        fn get_subscribers(&self) -> Vec<String> {
            vec![]
        }
    }

    // Helper to create test config
    fn create_test_config() -> Config {
        // Set test environment variables
        env::set_var("KEY_GENERATION_INTERVAL_MS", "100"); // Very short for testing
        env::set_var("ENABLE_HTTP_SERVER", "false"); // Disable HTTP for unit tests
        env::set_var("LIT_NETWORK", "datil-dev");
        env::set_var("GENERATION_ADAPTER", "aes256");
        env::set_var("ACCESS_CONTROL_ADAPTER", "lit-protocol");
        env::set_var("STORAGE_ADAPTER", "console");
        env::set_var("BROADCAST_ADAPTER", "console");

        Config::from_env().expect("Failed to create test config")
    }

    // Helper to create service with mock adapters
    fn create_mock_service(
        generation_fail: bool,
        access_control_fail: bool,
        storage_fail: bool,
        broadcast_fail: bool,
    ) -> (
        KeyGenerationService,
        Arc<AtomicUsize>,
        Arc<AtomicUsize>,
        usize,
        usize,
    ) {
        let config = create_test_config();
        let (message_sender, message_receiver) = mpsc::channel::<ServiceMessage>(100);

        let generation_adapter = MockGenerationAdapter::new("mock-generation", generation_fail);
        let access_control_adapter =
            MockAccessControlAdapter::new("mock-access-control", access_control_fail);
        let storage_adapter = MockStorageAdapter::new("mock-storage", storage_fail);
        let broadcast_adapter = MockBroadcastAdapter::new("mock-broadcast", broadcast_fail);

        let generation_call_count = generation_adapter.call_count.clone();
        let broadcast_count = broadcast_adapter.broadcast_count.clone();

        let service = KeyGenerationService {
            config,
            generation_adapter: Box::new(generation_adapter),
            access_control_adapter: Box::new(access_control_adapter),
            storage_adapter: Arc::new(storage_adapter),
            broadcast_adapter: Box::new(broadcast_adapter),
            is_running: Arc::new(Mutex::new(false)),
            is_processing: Arc::new(Mutex::new(false)),
            original_keys: Arc::new(Mutex::new(HashMap::new())),
            message_receiver: Some(message_receiver),
            message_sender,
            http_server_handle: None,
            timer_handle: None,
            message_loop_handle: None,
            rollup_client: None,
        };

        (service, generation_call_count, broadcast_count, 0, 0)
    }

    #[tokio::test]
    async fn test_service_message_types() {
        // Test that all ServiceMessage variants work correctly
        let messages = vec![ServiceMessage::GenerateKey, ServiceMessage::Shutdown];

        // Verify messages can be cloned and debugged
        for message in messages {
            let cloned = message.clone();
            let debug_str = format!("{:?}", cloned);
            assert!(!debug_str.is_empty());
        }
    }

    #[tokio::test]
    async fn test_timer_task_sends_periodic_messages() {
        let (sender, mut receiver) = mpsc::channel::<ServiceMessage>(10);
        let is_running = Arc::new(Mutex::new(true));
        let interval = Duration::from_millis(50);

        // Start timer task
        let timer_handle = tokio::spawn(timer_task(sender.clone(), interval, is_running.clone()));

        // Wait for a few messages
        let mut message_count = 0;
        let test_timeout = Duration::from_millis(200);
        let deadline = tokio::time::Instant::now() + test_timeout;

        while tokio::time::Instant::now() < deadline && message_count < 3 {
            if let Ok(Some(ServiceMessage::GenerateKey)) =
                timeout(Duration::from_millis(100), receiver.recv()).await
            {
                message_count += 1;
            }
        }

        // Stop the timer
        {
            let mut running = is_running.lock().unwrap();
            *running = false;
        }

        // Wait for timer to stop
        let _ = timeout(Duration::from_millis(100), timer_handle).await;

        assert!(
            message_count >= 2,
            "Expected at least 2 messages, got {}",
            message_count
        );
    }

    #[tokio::test]
    async fn test_generate_key_message_processing() {
        let (mut service, generation_count, broadcast_count, _, _) =
            create_mock_service(false, false, false, false);

        // Process a GenerateKey message
        let result = service.process_message(ServiceMessage::GenerateKey).await;

        match result {
            MessageResult::Success(msg) => {
                assert!(msg.contains("generated successfully"));
                assert_eq!(generation_count.load(Ordering::Relaxed), 1);
                assert_eq!(broadcast_count.load(Ordering::Relaxed), 1);
            }
            _ => panic!("Expected success result, got: {:?}", result),
        }
    }

    #[tokio::test]
    async fn test_shutdown_message_processing() {
        let (mut service, _, _, _, _) = create_mock_service(false, false, false, false);

        // Set service as running
        {
            let mut running = service.is_running.lock().unwrap();
            *running = true;
        }

        let result = service.process_message(ServiceMessage::Shutdown).await;

        match result {
            MessageResult::Success(msg) => {
                assert!(msg.contains("Shutdown initiated"));
                assert!(!*service.is_running.lock().unwrap());
            }
            _ => panic!("Expected success result, got: {:?}", result),
        }
    }

    #[tokio::test]
    async fn test_concurrent_key_generation_prevention() {
        let (mut service, generation_count, _, _, _) =
            create_mock_service(false, false, false, false);

        // Set processing flag to simulate ongoing generation
        {
            let mut processing = service.is_processing.lock().unwrap();
            *processing = true;
        }

        let result = service.process_message(ServiceMessage::GenerateKey).await;

        match result {
            MessageResult::Success(msg) => {
                assert!(msg.contains("skipped"));
                assert_eq!(generation_count.load(Ordering::Relaxed), 0); // Should not have generated
            }
            _ => panic!("Expected success result, got: {:?}", result),
        }
    }

    #[tokio::test]
    async fn test_adapter_failure_handling() {
        // Test with failing generation adapter
        let (mut service, _, _, _, _) = create_mock_service(true, false, false, false);

        let result = service.process_message(ServiceMessage::GenerateKey).await;

        match result {
            MessageResult::Error(msg) => {
                assert!(msg.contains("generation failed"));
            }
            _ => panic!("Expected error result, got: {:?}", result),
        }
    }

    #[tokio::test]
    async fn test_service_lifecycle() {
        // Create test config explicitly
        let config = Config {
            key_generation_interval_ms: 100,
            enable_http_server: false,
            http_port: 3000,
            lit_network: "datil-dev".to_string(),
            lit_chain: Some("base-sepolia".to_string()),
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
            broadcast_timeout: None,
            broadcast_use_colors: None,
            broadcast_include_metadata: None,
            notification_webhook: None,
            notification_api_key: None,
            use_mock_lit_protocol: false,
            mock_lit_encryption_delay_ms: None,
            extra_config: HashMap::new(),
            enable_rollup_transactions: false,
            rollup_private_key: None,
            rollup_url: None,
        };

        // Test config values
        assert_eq!(config.key_generation_interval_ms, 100);
        assert!(!config.enable_http_server);
        assert_eq!(config.lit_network, "datil-dev");
        assert_eq!(config.generation_adapter, "aes256");
        assert_eq!(config.access_control_adapter, "lit-protocol");
    }

    #[tokio::test]
    async fn test_message_channel_closure() {
        let (sender, receiver) = mpsc::channel::<ServiceMessage>(1);

        // Drop the sender to close the channel
        drop(sender);

        // Simulate message processing loop behavior
        let mut test_receiver = Some(receiver);
        let mut message_receiver = test_receiver.take().unwrap();

        let result = message_receiver.recv().await;
        assert!(result.is_none(), "Expected None when channel is closed");
    }
}

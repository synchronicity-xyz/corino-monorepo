use super::super::{AdapterError, BaseAdapter, BroadcastAdapter, BroadcastEvent};
use async_trait::async_trait;
use reqwest::{header::HeaderMap, Client};
use serde_json::json;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

pub struct WebhookAdapter {
    name: String,
    client: Client,
    subscribers: Arc<Mutex<HashSet<String>>>,
    api_key: Option<String>,
    _timeout: Duration, // Kept for future use
    include_metadata: bool,
}

impl WebhookAdapter {
    pub fn new(config: &crate::config::Config) -> Result<Self, AdapterError> {
        let timeout = Duration::from_millis(config.broadcast_timeout.unwrap_or(5000));
        let include_metadata = config.broadcast_include_metadata.unwrap_or(true);

        let client = Client::builder().timeout(timeout).build().map_err(|e| {
            AdapterError::Configuration(format!("Failed to create HTTP client: {}", e))
        })?;

        let mut subscribers = HashSet::new();

        // Add webhook URL if configured
        if let Some(webhook_url) = config.get_webhook_url() {
            subscribers.insert(webhook_url);
        }

        if subscribers.is_empty() {
            return Err(AdapterError::Configuration(
                "Webhook adapter requires at least one webhook URL".to_string(),
            ));
        }

        Ok(Self {
            name: "webhook".to_string(),
            client,
            subscribers: Arc::new(Mutex::new(subscribers)),
            api_key: config.get_api_key(),
            _timeout: timeout,
            include_metadata,
        })
    }

    fn build_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();

        // These are static strings, so parsing should never fail
        if let Ok(content_type) = "application/json".parse() {
            headers.insert(reqwest::header::CONTENT_TYPE, content_type);
        }

        if let Some(api_key) = &self.api_key {
            let bearer_token = format!("Bearer {}", api_key);
            if let Ok(auth_header) = bearer_token.parse() {
                headers.insert(reqwest::header::AUTHORIZATION, auth_header);
            }
        }

        headers
    }

    fn build_payload(&self, event: &BroadcastEvent) -> serde_json::Value {
        let mut payload = json!({
            "type": event.event_type,
            "keyId": event.key_id,
            "timestamp": event.timestamp.to_rfc3339()
        });

        if self.include_metadata {
            if let Some(metadata) = &event.metadata {
                payload["metadata"] = json!(metadata);
            }
        }

        payload
    }
}

#[async_trait]
impl BaseAdapter for WebhookAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        tracing::info!(
            "Webhook broadcast adapter initialized with {} subscribers",
            self.get_subscribers().len()
        );
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        let subscribers = self.subscribers.lock().await;

        if subscribers.is_empty() {
            return Err(AdapterError::HealthCheck(
                "No webhook subscribers configured".to_string(),
            ));
        }

        // Try a simple HTTP HEAD request to each subscriber to check connectivity
        let headers = self.build_headers();
        let mut errors = Vec::new();

        for url in subscribers.iter() {
            match self.client.head(url).headers(headers.clone()).send().await {
                Ok(response) => {
                    if !response.status().is_success() && response.status() != 405 {
                        // 405 Method Not Allowed is acceptable for HEAD requests
                        errors.push(format!("{}: HTTP {}", url, response.status()));
                    }
                }
                Err(e) => {
                    errors.push(format!("{}: {}", url, e));
                }
            }
        }

        if !errors.is_empty() {
            return Err(AdapterError::HealthCheck(format!(
                "Webhook health check failed: {}",
                errors.join(", ")
            )));
        }

        Ok(())
    }
}

#[async_trait]
impl BroadcastAdapter for WebhookAdapter {
    async fn broadcast(&self, event: &BroadcastEvent) -> Result<(), AdapterError> {
        let subscribers = {
            let guard = self.subscribers.lock().await;
            guard.clone()
        };

        if subscribers.is_empty() {
            return Err(AdapterError::Broadcast(
                "No webhook subscribers".to_string(),
            ));
        }

        let headers = self.build_headers();
        let payload = self.build_payload(event);
        let payload_string = serde_json::to_string(&payload)
            .map_err(|e| AdapterError::Broadcast(format!("Failed to serialize payload: {}", e)))?;

        // Send to all subscribers in parallel
        let mut handles = Vec::new();

        for url in subscribers {
            let client = self.client.clone();
            let headers = headers.clone();
            let payload = payload_string.clone();
            let url_clone = url.clone();

            let handle = tokio::spawn(async move {
                let result = client
                    .post(&url_clone)
                    .headers(headers)
                    .body(payload)
                    .send()
                    .await;

                match result {
                    Ok(response) => {
                        if response.status().is_success() {
                            tracing::debug!("Successfully sent webhook to {}", url_clone);
                            Ok(())
                        } else {
                            let error = format!(
                                "Webhook {} returned HTTP {}",
                                url_clone,
                                response.status()
                            );
                            tracing::error!("{}", error);
                            Err(error)
                        }
                    }
                    Err(e) => {
                        let error = format!("Failed to send webhook to {}: {}", url_clone, e);
                        tracing::error!("{}", error);
                        Err(error)
                    }
                }
            });

            handles.push(handle);
        }

        // Wait for all webhooks to complete and collect errors
        let mut errors = Vec::new();
        for handle in handles {
            match handle.await {
                Ok(Ok(())) => {} // Success
                Ok(Err(error)) => errors.push(error),
                Err(e) => errors.push(format!("Task failed: {}", e)),
            }
        }

        // Return error if any webhooks failed
        if !errors.is_empty() {
            return Err(AdapterError::Broadcast(format!(
                "Some webhooks failed: {}",
                errors.join(", ")
            )));
        }

        Ok(())
    }

    async fn add_subscriber(&self, endpoint: &str) -> Result<(), AdapterError> {
        let mut subscribers = self.subscribers.lock().await;

        if subscribers.insert(endpoint.to_string()) {
            tracing::info!("Added webhook subscriber: {}", endpoint);
        } else {
            tracing::warn!("Webhook subscriber already exists: {}", endpoint);
        }

        Ok(())
    }

    async fn remove_subscriber(&self, endpoint: &str) -> Result<(), AdapterError> {
        let mut subscribers = self.subscribers.lock().await;

        if subscribers.remove(endpoint) {
            tracing::info!("Removed webhook subscriber: {}", endpoint);
        } else {
            tracing::warn!("Webhook subscriber not found: {}", endpoint);
        }

        Ok(())
    }

    fn get_subscribers(&self) -> Vec<String> {
        // Note: This method is sync, so we need to use try_lock
        // In a real implementation, this should probably be made async
        match self.subscribers.try_lock() {
            Ok(guard) => guard.iter().cloned().collect(),
            Err(_) => {
                tracing::warn!("Failed to lock subscribers for get_subscribers");
                vec![]
            }
        }
    }
}

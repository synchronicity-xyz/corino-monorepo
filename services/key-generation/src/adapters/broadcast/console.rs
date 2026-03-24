use super::super::{AdapterError, BaseAdapter, BroadcastAdapter, BroadcastEvent};
use async_trait::async_trait;

pub struct ConsoleAdapter {
    name: String,
    use_colors: bool,
}

impl ConsoleAdapter {
    pub fn new(config: &crate::config::Config) -> Result<Self, AdapterError> {
        let use_colors = config.broadcast_use_colors.unwrap_or(true);

        Ok(Self {
            name: "console".to_string(),
            use_colors,
        })
    }

    fn format_message(&self, event: &BroadcastEvent) -> String {
        if self.use_colors {
            format!(
                "\x1b[32m[BROADCAST]\x1b[0m \x1b[36m{}\x1b[0m - Key \x1b[33m{}\x1b[0m available at \x1b[90m{}\x1b[0m",
                event.event_type,
                event.key_id,
                event.timestamp.format("%Y-%m-%d %H:%M:%S UTC")
            )
        } else {
            format!(
                "[BROADCAST] {} - Key {} available at {}",
                event.event_type,
                event.key_id,
                event.timestamp.format("%Y-%m-%d %H:%M:%S UTC")
            )
        }
    }
}

#[async_trait]
impl BaseAdapter for ConsoleAdapter {
    fn name(&self) -> &str {
        &self.name
    }

    async fn initialize(&mut self) -> Result<(), AdapterError> {
        tracing::info!("Console broadcast adapter initialized - events will be logged to console");
        Ok(())
    }

    async fn health_check(&self) -> Result<(), AdapterError> {
        Ok(()) // Console is always healthy
    }
}

#[async_trait]
impl BroadcastAdapter for ConsoleAdapter {
    async fn broadcast(&self, event: &BroadcastEvent) -> Result<(), AdapterError> {
        tracing::info!("{}", self.format_message(event));

        // If metadata is included, also log it
        if let Some(metadata) = &event.metadata {
            let metadata_json = serde_json::to_string_pretty(metadata)
                .unwrap_or_else(|_| "Invalid metadata".to_string());

            tracing::debug!("Broadcast metadata: {}", metadata_json);
        }

        Ok(())
    }

    async fn add_subscriber(&self, _endpoint: &str) -> Result<(), AdapterError> {
        tracing::warn!("Console adapter does not support dynamic subscribers");
        Ok(()) // No-op for console adapter
    }

    async fn remove_subscriber(&self, _endpoint: &str) -> Result<(), AdapterError> {
        tracing::warn!("Console adapter does not support dynamic subscribers");
        Ok(()) // No-op for console adapter
    }

    fn get_subscribers(&self) -> Vec<String> {
        vec!["console".to_string()] // Always has console as a "subscriber"
    }
}

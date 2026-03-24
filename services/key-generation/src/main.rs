use anyhow::Result;

mod adapters;
mod config;
mod http;
#[cfg(feature = "rollup")]
mod rollup;
mod service;

use config::Config;
use service::KeyGenerationService;

#[tokio::main]
async fn main() -> Result<()> {
    // Debug: Write environment variables to file for debugging
    if let Ok(mut file) = std::fs::File::create("/tmp/key-gen-debug.txt") {
        use std::io::Write;
        writeln!(file, "===== KEY-GENERATION SERVICE STARTING =====").ok();
        writeln!(
            file,
            "BROADCAST_ADAPTER: {:?}",
            std::env::var("BROADCAST_ADAPTER")
        )
        .ok();
        writeln!(
            file,
            "BROADCAST_WEBHOOK_URL: {:?}",
            std::env::var("BROADCAST_WEBHOOK_URL")
        )
        .ok();
        writeln!(
            file,
            "BROADCAST_WEBHOOKURL: {:?}",
            std::env::var("BROADCAST_WEBHOOKURL")
        )
        .ok();
    }

    // Debug: Print environment variables before anything else
    eprintln!("===== KEY-GENERATION SERVICE STARTING =====");
    eprintln!(
        "BROADCAST_ADAPTER env: {:?}",
        std::env::var("BROADCAST_ADAPTER")
    );
    eprintln!(
        "BROADCAST_WEBHOOK_URL env: {:?}",
        std::env::var("BROADCAST_WEBHOOK_URL")
    );

    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // Load configuration
    let config = Config::from_env()?;

    // Debug: Log adapter configuration
    tracing::info!("Loaded configuration:");
    tracing::info!("  Broadcast adapter: {}", config.broadcast_adapter);
    tracing::info!(
        "  Broadcast webhook URL: {:?}",
        config.broadcast_webhook_url
    );

    // Create and start the key generation service
    let mut service = KeyGenerationService::new(config).await?;

    service.start().await?;

    // Wait for shutdown signal
    tokio::signal::ctrl_c().await?;
    tracing::info!("Received shutdown signal");

    service.stop().await?;
    tracing::info!("Service stopped successfully");

    Ok(())
}

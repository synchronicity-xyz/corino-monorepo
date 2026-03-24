mod auth;
mod config;
mod service;
mod types;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Json,
    routing::{get, post},
    Router,
};
use chrono::Utc;
use config::{get_port, get_webhook_auth_key, KeyRetrievalConfig};
use service::KeyRetrievalService;
use std::{collections::HashMap, sync::Arc};
use tower::ServiceBuilder;
use tower_http::cors::CorsLayer;
use tracing::{error, info};
use types::*;

#[derive(Clone)]
struct AppState {
    service: KeyRetrievalService,
    webhook_auth_key: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!("Starting Key Retrieval Service");

    // Load configuration
    let config = KeyRetrievalConfig::from_env().map_err(|e| {
        error!("Failed to load configuration: {}", e);
        e
    })?;

    let webhook_auth_key = get_webhook_auth_key();
    let port = get_port();

    // Initialize service
    let service = KeyRetrievalService::new(config);
    service.initialize().await.map_err(|e| {
        error!("Failed to initialize service: {}", e);
        e
    })?;

    let app_state = AppState {
        service,
        webhook_auth_key,
    };

    // Build router
    let app = Router::new()
        .route("/health", get(health_check))
        .route("/status", get(status_check))
        .route("/keys", get(list_keys))
        .route("/keys/{key_id}", get(get_key))
        .route("/webhook", post(webhook_handler))
        .route("/refresh-session", post(refresh_session))
        .layer(ServiceBuilder::new().layer(CorsLayer::permissive()))
        .with_state(Arc::new(app_state));

    info!("Starting server on port {}", port);

    // Start server
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;

    // Setup graceful shutdown
    let server = axum::serve(listener, app);

    // Handle shutdown signals
    tokio::select! {
        result = server => {
            if let Err(e) = result {
                error!("Server error: {}", e);
            }
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Received shutdown signal");
        }
    }

    info!("Server shutting down");
    Ok(())
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        timestamp: Utc::now(),
    })
}

async fn status_check(State(app_state): State<Arc<AppState>>) -> Json<StatusResponse> {
    Json(app_state.service.get_status())
}

async fn list_keys(
    State(app_state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<KeyListResponse>, (StatusCode, Json<ErrorResponse>)> {
    let limit = params
        .get("limit")
        .and_then(|l| l.parse().ok())
        .unwrap_or(10);

    match app_state.service.list_available_keys(limit).await {
        Ok(keys) => Ok(Json(keys)),
        Err(e) => {
            error!("Failed to list keys: {}", e);
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    error_code: None,
                }),
            ))
        }
    }
}

async fn get_key(
    State(app_state): State<Arc<AppState>>,
    Path(key_id): Path<String>,
) -> Result<Json<KeyRetrievalResult>, (StatusCode, Json<ErrorResponse>)> {
    if key_id.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Key ID required".to_string(),
                error_code: None,
            }),
        ));
    }

    match app_state.service.retrieve_and_decrypt_key(&key_id).await {
        Ok(result) => Ok(Json(result)),
        Err(e) => {
            error!("Failed to retrieve key '{}': {}", key_id, e);

            // Handle access control errors specifically
            let status_code = if e.to_string().contains("access control")
                || e.to_string().contains("not authorized")
            {
                StatusCode::UNAUTHORIZED
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };

            Err((
                status_code,
                Json(ErrorResponse {
                    error: e.to_string(),
                    error_code: if status_code == StatusCode::UNAUTHORIZED {
                        Some("NodeAccessControlConditionsReturnedNotAuthorized".to_string())
                    } else {
                        None
                    },
                }),
            ))
        }
    }
}

async fn webhook_handler(
    State(app_state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<SuccessResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check webhook authentication if configured
    if let Some(auth_key) = &app_state.webhook_auth_key {
        let auth_header = headers.get("authorization").and_then(|h| h.to_str().ok());

        match auth_header {
            Some(header) if header.starts_with("Bearer ") => {
                let token = &header[7..];
                if token != auth_key {
                    return Err((
                        StatusCode::UNAUTHORIZED,
                        Json(ErrorResponse {
                            error: "Invalid token".to_string(),
                            error_code: None,
                        }),
                    ));
                }
            }
            _ => {
                return Err((
                    StatusCode::UNAUTHORIZED,
                    Json(ErrorResponse {
                        error: "Invalid authorization".to_string(),
                        error_code: None,
                    }),
                ));
            }
        }
    }

    // Parse webhook payload
    let webhook_payload: WebhookPayload = serde_json::from_value(payload).map_err(|e| {
        error!("Failed to parse webhook payload: {}", e);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid webhook payload".to_string(),
                error_code: None,
            }),
        )
    })?;

    // Validate payload type
    if !webhook_payload.is_key_generation_payload()
        && !webhook_payload.is_broadcast_event()
        && !webhook_payload.is_key_generated_rollup_event()
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Invalid webhook payload".to_string(),
                error_code: None,
            }),
        ));
    }

    // Handle webhook
    match app_state.service.handle_webhook(webhook_payload).await {
        Ok(()) => Ok(Json(SuccessResponse {
            success: true,
            message: None,
            timestamp: Utc::now(),
        })),
        Err(e) => {
            error!("Webhook processing failed: {}", e);
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    error_code: None,
                }),
            ))
        }
    }
}

async fn refresh_session(
    State(app_state): State<Arc<AppState>>,
) -> Result<Json<SuccessResponse>, (StatusCode, Json<ErrorResponse>)> {
    match app_state.service.refresh_session_signatures().await {
        Ok(()) => Ok(Json(SuccessResponse {
            success: true,
            message: Some("Session signatures refreshed".to_string()),
            timestamp: Utc::now(),
        })),
        Err(e) => {
            error!("Failed to refresh session signatures: {}", e);
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    error_code: None,
                }),
            ))
        }
    }
}

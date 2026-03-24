use crate::adapters::{EncryptedKey, GeneratedKey, HealthStatus};
use crate::service::ServiceMessage;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::Json,
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tower::ServiceBuilder;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

// Application state
#[derive(Clone)]
pub struct AppState {
    pub original_keys: Arc<Mutex<HashMap<Uuid, GeneratedKey>>>,
    pub storage_adapter: Arc<dyn crate::adapters::StorageAdapter>,
    pub message_sender: mpsc::Sender<ServiceMessage>,
}

// Query parameters for listing keys
#[derive(Deserialize)]
pub struct ListKeysQuery {
    #[allow(dead_code)]
    offset: Option<usize>,
    #[allow(dead_code)]
    limit: Option<usize>,
}

// Response types
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HealthResponse {
    status: String,
    adapters: Vec<HealthStatus>,
    timestamp: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusResponse {
    service: String,
    version: String,
    running: bool,
    processing: bool,
    timestamp: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeyListResponse {
    keys: Vec<EncryptedKey>,
    total: usize,
    offset: usize,
    limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ErrorResponse {
    error: String,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GenerateKeyResponse {
    message: String,
    status: String,
}

// Response structures matching key-retrieval expectations
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeyGenerationPayload {
    #[serde(rename = "keyId")]
    pub key_id: String,
    #[serde(rename = "encryptedKey")]
    pub encrypted_key: EncryptedKeyData,
    #[serde(rename = "retrievedAt")]
    pub retrieved_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EncryptedKeyData {
    #[serde(rename = "encryptedData")]
    pub encrypted_data: String,
    #[serde(rename = "accessControlConditions")]
    pub access_control_conditions: Vec<serde_json::Value>,
    pub algorithm: String,
    pub metadata: EncryptedKeyMetadata,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EncryptedKeyMetadata {
    pub id: String,
    pub timestamp: String,
    #[serde(rename = "dataToEncryptHash")]
    pub data_to_encrypt_hash: String,
    pub chain: String,
    #[serde(rename = "litFormat")]
    pub lit_format: LitFormatData,
    #[serde(rename = "conditionsUsed")]
    pub conditions_used: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LitFormatData {
    pub ciphertext: String,
    #[serde(rename = "dataToEncryptHash")]
    pub data_to_encrypt_hash: String,
    #[serde(rename = "evmContractConditions")]
    pub evm_contract_conditions: Vec<serde_json::Value>,
    pub chain: String,
    #[serde(rename = "dataType")]
    pub data_type: String,
}

pub fn create_http_server(
    original_keys: Arc<Mutex<HashMap<Uuid, GeneratedKey>>>,
    storage_adapter: Arc<dyn crate::adapters::StorageAdapter>,
    message_sender: mpsc::Sender<ServiceMessage>,
) -> Router {
    let state = AppState {
        original_keys,
        storage_adapter,
        message_sender,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);

    Router::new()
        .route("/health", get(health_handler))
        .route("/status", get(status_handler))
        .route("/keys", get(list_keys_handler))
        .route("/keys/{id}", get(get_key_handler))
        .route("/admin/generate", post(generate_key_handler))
        .layer(ServiceBuilder::new().layer(cors))
        .with_state(state)
}

// Handler functions
async fn health_handler(
    State(_state): State<AppState>,
) -> Result<Json<HealthResponse>, StatusCode> {
    // Note: In a real implementation, we'd need to pass the service instance
    // For now, return a simple healthy response
    let response = HealthResponse {
        status: "healthy".to_string(),
        adapters: vec![], // Would be populated with actual adapter health status
        timestamp: chrono::Utc::now().to_rfc3339(),
    };

    Ok(Json(response))
}

async fn status_handler(State(_state): State<AppState>) -> Json<StatusResponse> {
    let response = StatusResponse {
        service: "key-generation-rust".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        running: true,     // Would check actual service state
        processing: false, // Would check actual processing state
        timestamp: chrono::Utc::now().to_rfc3339(),
    };

    Json(response)
}

async fn list_keys_handler(
    Query(params): Query<ListKeysQuery>,
    State(state): State<AppState>,
) -> Result<Json<KeyListResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Retrieve keys from storage adapter
    match state
        .storage_adapter
        .list(params.offset, params.limit)
        .await
    {
        Ok(keys) => {
            let response = KeyListResponse {
                keys: keys.clone(),
                total: keys.len(),
                offset: params.offset.unwrap_or(0),
                limit: params.limit,
            };
            Ok(Json(response))
        }
        Err(e) => {
            tracing::error!("Failed to list keys: {:?}", e);
            let error_response = ErrorResponse {
                error: "storage_error".to_string(),
                message: "Failed to list keys from storage".to_string(),
            };
            Err((StatusCode::INTERNAL_SERVER_ERROR, Json(error_response)))
        }
    }
}

async fn get_key_handler(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<KeyGenerationPayload>, (StatusCode, Json<ErrorResponse>)> {
    // Parse key ID
    let key_id = match Uuid::parse_str(&id) {
        Ok(uuid) => uuid,
        Err(_) => {
            let error_response = ErrorResponse {
                error: "invalid_key_id".to_string(),
                message: "Key ID must be a valid UUID".to_string(),
            };
            return Err((StatusCode::BAD_REQUEST, Json(error_response)));
        }
    };

    // Retrieve from storage adapter
    match state.storage_adapter.retrieve(&key_id).await {
        Ok(Some(encrypted_key)) => {
            tracing::debug!("Retrieved key {} from storage", key_id);

            // Transform EncryptedKey to KeyGenerationPayload
            let payload = transform_to_key_generation_payload(encrypted_key);
            Ok(Json(payload))
        }
        Ok(None) => {
            let error_response = ErrorResponse {
                error: "key_not_found".to_string(),
                message: format!("Key {} not found in storage", key_id),
            };
            Err((StatusCode::NOT_FOUND, Json(error_response)))
        }
        Err(e) => {
            tracing::error!("Failed to retrieve key {}: {:?}", key_id, e);
            let error_response = ErrorResponse {
                error: "storage_error".to_string(),
                message: "Failed to retrieve key from storage".to_string(),
            };
            Err((StatusCode::INTERNAL_SERVER_ERROR, Json(error_response)))
        }
    }
}

async fn generate_key_handler(
    State(state): State<AppState>,
) -> Result<Json<GenerateKeyResponse>, (StatusCode, Json<ErrorResponse>)> {
    tracing::info!("Received manual key generation request");

    // Send GenerateKey message to service
    match state.message_sender.send(ServiceMessage::GenerateKey).await {
        Ok(_) => {
            tracing::info!("Key generation message sent successfully");
            let response = GenerateKeyResponse {
                message: "Key generation triggered successfully".to_string(),
                status: "accepted".to_string(),
            };
            Ok(Json(response))
        }
        Err(e) => {
            tracing::error!("Failed to send key generation message: {:?}", e);
            let error_response = ErrorResponse {
                error: "service_error".to_string(),
                message: "Failed to trigger key generation".to_string(),
            };
            Err((StatusCode::INTERNAL_SERVER_ERROR, Json(error_response)))
        }
    }
}

// Transform internal EncryptedKey to KeyGenerationPayload for API response
fn transform_to_key_generation_payload(encrypted_key: EncryptedKey) -> KeyGenerationPayload {
    // Extract metadata fields
    let data_to_encrypt_hash = encrypted_key
        .metadata
        .get("dataToEncryptHash")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let chain = encrypted_key
        .metadata
        .get("chain")
        .and_then(|v| v.as_str())
        .unwrap_or("baseSepolia")
        .to_string();

    let ciphertext = encrypted_key
        .metadata
        .get("ciphertext")
        .and_then(|v| v.as_str())
        .unwrap_or(&encrypted_key.encrypted_data)
        .to_string();

    let evm_contract_conditions = encrypted_key
        .metadata
        .get("evmContractConditions")
        .and_then(|v| v.as_array())
        .map(|arr| arr.clone())
        .unwrap_or_else(Vec::new);

    // Convert access_control_conditions to Vec if it's an array
    let acc_conditions =
        if let serde_json::Value::Array(arr) = &encrypted_key.access_control_conditions {
            arr.clone()
        } else {
            vec![encrypted_key.access_control_conditions.clone()]
        };

    let lit_format = LitFormatData {
        ciphertext,
        data_to_encrypt_hash: data_to_encrypt_hash.clone(),
        evm_contract_conditions,
        chain: chain.clone(),
        data_type: "string".to_string(),
    };

    let metadata = EncryptedKeyMetadata {
        id: encrypted_key.id.to_string(),
        timestamp: encrypted_key.created_at.to_rfc3339(),
        data_to_encrypt_hash,
        chain,
        lit_format,
        conditions_used: "evm".to_string(),
    };

    let encrypted_key_data = EncryptedKeyData {
        encrypted_data: encrypted_key.encrypted_data,
        access_control_conditions: acc_conditions,
        algorithm: encrypted_key.algorithm,
        metadata,
    };

    KeyGenerationPayload {
        key_id: encrypted_key.id.to_string(),
        encrypted_key: encrypted_key_data,
        retrieved_at: chrono::Utc::now().to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_health_response_serialization() {
        let response = HealthResponse {
            status: "healthy".to_string(),
            adapters: vec![],
            timestamp: "2025-01-13T12:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&response).expect("Failed to serialize");
        assert!(json.contains("\"status\":\"healthy\""));
        assert!(json.contains("\"adapters\":[]"));
        assert!(json.contains("\"timestamp\":\"2025-01-13T12:00:00Z\""));
    }

    #[test]
    fn test_status_response_serialization() {
        let response = StatusResponse {
            service: "key-generation-rust".to_string(),
            version: "1.0.0".to_string(),
            running: true,
            processing: false,
            timestamp: "2025-01-13T12:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&response).expect("Failed to serialize");
        assert!(json.contains("\"service\":\"key-generation-rust\""));
        assert!(json.contains("\"version\":\"1.0.0\""));
        assert!(json.contains("\"running\":true"));
        assert!(json.contains("\"processing\":false"));
    }

    #[test]
    fn test_key_list_response_serialization() {
        let response = KeyListResponse {
            keys: vec![],
            total: 0,
            offset: 0,
            limit: Some(10),
        };

        let json = serde_json::to_string(&response).expect("Failed to serialize");
        assert!(json.contains("\"keys\":[]"));
        assert!(json.contains("\"total\":0"));
        assert!(json.contains("\"offset\":0"));
        assert!(json.contains("\"limit\":10"));
    }

    #[test]
    fn test_error_response_serialization() {
        let response = ErrorResponse {
            error: "invalid_input".to_string(),
            message: "Invalid key ID provided".to_string(),
        };

        let json = serde_json::to_string(&response).expect("Failed to serialize");
        assert!(json.contains("\"error\":\"invalid_input\""));
        assert!(json.contains("\"message\":\"Invalid key ID provided\""));
    }

    #[test]
    fn test_health_response_equality() {
        let response1 = HealthResponse {
            status: "healthy".to_string(),
            adapters: vec![],
            timestamp: "2025-01-13T12:00:00Z".to_string(),
        };

        let response2 = HealthResponse {
            status: "healthy".to_string(),
            adapters: vec![],
            timestamp: "2025-01-13T12:00:00Z".to_string(),
        };

        assert_eq!(response1, response2);
    }

    #[test]
    fn test_status_response_equality() {
        let response1 = StatusResponse {
            service: "key-generation-rust".to_string(),
            version: "1.0.0".to_string(),
            running: true,
            processing: false,
            timestamp: "2025-01-13T12:00:00Z".to_string(),
        };

        let response2 = response1.clone();
        assert_eq!(response1, response2);
    }

    #[test]
    fn test_error_response_equality() {
        let error1 = ErrorResponse {
            error: "not_found".to_string(),
            message: "Resource not found".to_string(),
        };

        let error2 = error1.clone();
        assert_eq!(error1, error2);
    }

    #[test]
    fn test_key_list_response_with_limit() {
        let response = KeyListResponse {
            keys: vec![],
            total: 100,
            offset: 20,
            limit: Some(10),
        };

        assert_eq!(response.total, 100);
        assert_eq!(response.offset, 20);
        assert_eq!(response.limit, Some(10));
    }

    #[test]
    fn test_key_list_response_without_limit() {
        let response = KeyListResponse {
            keys: vec![],
            total: 50,
            offset: 0,
            limit: None,
        };

        assert_eq!(response.total, 50);
        assert_eq!(response.limit, None);
    }
}

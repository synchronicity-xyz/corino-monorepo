//! Common HTTP response types and utilities

use crate::errors::NebulaError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Standard health check response
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub timestamp: DateTime<Utc>,
}

impl HealthResponse {
    pub fn healthy() -> Self {
        Self {
            status: "healthy".to_string(),
            timestamp: Utc::now(),
        }
    }

    pub fn unhealthy() -> Self {
        Self {
            status: "unhealthy".to_string(),
            timestamp: Utc::now(),
        }
    }
}

/// Standard error response
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
    pub error_code: Option<String>,
    pub timestamp: DateTime<Utc>,
}

impl ErrorResponse {
    pub fn new<S: Into<String>>(error: S) -> Self {
        Self {
            error: error.into(),
            error_code: None,
            timestamp: Utc::now(),
        }
    }

    pub fn with_code<S: Into<String>>(error: S, code: S) -> Self {
        Self {
            error: error.into(),
            error_code: Some(code.into()),
            timestamp: Utc::now(),
        }
    }

    pub fn from_nebula_error(error: &NebulaError) -> Self {
        Self {
            error: error.to_string(),
            error_code: Some(error.error_code().to_string()),
            timestamp: Utc::now(),
        }
    }
}

/// Standard success response
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuccessResponse {
    pub success: bool,
    pub message: Option<String>,
    pub timestamp: DateTime<Utc>,
}

impl SuccessResponse {
    pub fn new() -> Self {
        Self {
            success: true,
            message: None,
            timestamp: Utc::now(),
        }
    }

    pub fn with_message<S: Into<String>>(message: S) -> Self {
        Self {
            success: true,
            message: Some(message.into()),
            timestamp: Utc::now(),
        }
    }
}

impl Default for SuccessResponse {
    fn default() -> Self {
        Self::new()
    }
}

/// Implementation of IntoResponse for NebulaError to automatically convert to HTTP responses
impl IntoResponse for NebulaError {
    fn into_response(self) -> Response {
        let status_code = match &self {
            NebulaError::Configuration { .. } => StatusCode::BAD_REQUEST,
            NebulaError::KeyGeneration { .. } => StatusCode::INTERNAL_SERVER_ERROR,
            NebulaError::KeyRetrieval { .. } => StatusCode::INTERNAL_SERVER_ERROR,
            NebulaError::AccessControl { .. } => StatusCode::UNAUTHORIZED,
            NebulaError::Storage { .. } => StatusCode::INTERNAL_SERVER_ERROR,
            NebulaError::Network { .. } => StatusCode::SERVICE_UNAVAILABLE,
            NebulaError::Authentication { .. } => StatusCode::UNAUTHORIZED,
            NebulaError::Validation { .. } => StatusCode::BAD_REQUEST,
            NebulaError::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        };

        let error_response = ErrorResponse::from_nebula_error(&self);
        (status_code, Json(error_response)).into_response()
    }
}

/// Utility type for API responses that can be either success data or error
pub type ApiResult<T> = Result<Json<T>, NebulaError>;

/// Helper function to create a JSON response
pub fn json_response<T: Serialize>(data: T) -> Json<T> {
    Json(data)
}

/// Helper function to create an error response with status code
pub fn error_response(status: StatusCode, error: &str) -> Response {
    let error_resp = ErrorResponse::new(error);
    (status, Json(error_resp)).into_response()
}

/// Helper function to create a success response
pub fn success_response() -> Json<SuccessResponse> {
    Json(SuccessResponse::new())
}

/// Helper function to create a success response with message
pub fn success_response_with_message<S: Into<String>>(message: S) -> Json<SuccessResponse> {
    Json(SuccessResponse::with_message(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestAssertions;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use serde_json;

    #[test]
    fn test_health_response_healthy() {
        let response = HealthResponse::healthy();
        assert_eq!(response.status, "healthy");
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_health_response_unhealthy() {
        let response = HealthResponse::unhealthy();
        assert_eq!(response.status, "unhealthy");
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_error_response_new() {
        let response = ErrorResponse::new("Something went wrong");
        assert_eq!(response.error, "Something went wrong");
        assert!(response.error_code.is_none());
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_error_response_with_code() {
        let response = ErrorResponse::with_code("Database error", "DB_CONNECTION_FAILED");
        assert_eq!(response.error, "Database error");
        assert_eq!(
            response.error_code,
            Some("DB_CONNECTION_FAILED".to_string())
        );
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_error_response_from_nebula_error() {
        let nebula_error = NebulaError::validation("Invalid input data");
        let response = ErrorResponse::from_nebula_error(&nebula_error);

        assert!(response.error.contains("Invalid input data"));
        assert_eq!(response.error_code, Some("VALIDATION_ERROR".to_string()));
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_success_response_new() {
        let response = SuccessResponse::new();
        assert_eq!(response.success, true);
        assert!(response.message.is_none());
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_success_response_with_message() {
        let response = SuccessResponse::with_message("Operation completed successfully");
        assert_eq!(response.success, true);
        assert_eq!(
            response.message,
            Some("Operation completed successfully".to_string())
        );
        TestAssertions::assert_recent_timestamp(&response.timestamp);
        TestAssertions::assert_json_round_trip(&response);
    }

    #[test]
    fn test_nebula_error_into_response_status_codes() {
        // Test all error variants map to correct HTTP status codes
        let test_cases = [
            (
                NebulaError::Configuration {
                    message: "test".to_string(),
                },
                StatusCode::BAD_REQUEST,
            ),
            (
                NebulaError::KeyGeneration {
                    message: "test".to_string(),
                },
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                NebulaError::KeyRetrieval {
                    message: "test".to_string(),
                },
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                NebulaError::AccessControl {
                    message: "test".to_string(),
                },
                StatusCode::UNAUTHORIZED,
            ),
            (
                NebulaError::Storage {
                    message: "test".to_string(),
                },
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                NebulaError::Network {
                    message: "test".to_string(),
                },
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            (
                NebulaError::Authentication {
                    message: "test".to_string(),
                },
                StatusCode::UNAUTHORIZED,
            ),
            (
                NebulaError::Validation {
                    message: "test".to_string(),
                },
                StatusCode::BAD_REQUEST,
            ),
            (
                NebulaError::Internal {
                    message: "test".to_string(),
                },
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ];

        for (error, expected_status) in test_cases {
            let response = error.into_response();
            assert_eq!(response.status(), expected_status);
        }
    }

    #[test]
    fn test_json_response_helper() {
        let data = serde_json::json!({
            "test": "value",
            "number": 42
        });

        let response = json_response(data.clone());

        // Verify it's a Json wrapper
        let Json(inner_data) = response;
        assert_eq!(inner_data, data);
    }

    #[test]
    fn test_success_response_helper() {
        let response = success_response();

        // Verify it's a Json<SuccessResponse>
        let Json(success) = response;
        assert_eq!(success.success, true);
        assert!(success.message.is_none());
        TestAssertions::assert_recent_timestamp(&success.timestamp);
    }

    #[test]
    fn test_success_response_with_message_helper() {
        let message = "Task completed successfully";
        let response = success_response_with_message(message);

        let Json(success) = response;
        assert_eq!(success.success, true);
        assert_eq!(success.message, Some(message.to_string()));
        TestAssertions::assert_recent_timestamp(&success.timestamp);
    }

    #[test]
    fn test_api_result_type_alias() {
        // Test successful ApiResult
        let success_result: ApiResult<serde_json::Value> = Ok(json_response(serde_json::json!({
            "data": "success"
        })));
        assert!(success_result.is_ok());

        // Test error ApiResult
        let error_result: ApiResult<serde_json::Value> =
            Err(NebulaError::validation("Invalid input"));
        assert!(error_result.is_err());

        let error = error_result.unwrap_err();
        assert_eq!(error.error_code(), "VALIDATION_ERROR");
    }

    #[test]
    fn test_complex_error_scenarios() {
        // Test various NebulaError scenarios and their HTTP mappings
        let errors = [
            (
                NebulaError::configuration("Missing config file"),
                StatusCode::BAD_REQUEST,
            ),
            (
                NebulaError::key_generation("Encryption failed"),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                NebulaError::access_control("TEE not active"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                NebulaError::authentication("Invalid signature"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                NebulaError::validation("Malformed JSON"),
                StatusCode::BAD_REQUEST,
            ),
            (
                NebulaError::network("Lit Protocol unreachable"),
                StatusCode::SERVICE_UNAVAILABLE,
            ),
        ];

        for (error, expected_status) in errors {
            // Test HTTP response mapping
            let http_response = error.clone().into_response();
            assert_eq!(http_response.status(), expected_status);

            // Test ErrorResponse creation
            let error_response = ErrorResponse::from_nebula_error(&error);
            assert!(error_response.error_code.is_some());
            assert_eq!(
                error_response.error_code.as_ref().unwrap(),
                error.error_code()
            );

            // Test JSON serialization
            TestAssertions::assert_json_round_trip(&error_response);
        }
    }
}

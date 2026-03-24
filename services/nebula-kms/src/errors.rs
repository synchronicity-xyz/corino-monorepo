//! Unified error handling for Nebula KMS services

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Type alias for Results using NebulaError
pub type NebulaResult<T> = Result<T, NebulaError>;

/// Unified error type for Nebula KMS services
#[derive(Error, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "error_type", content = "details")]
pub enum NebulaError {
    #[error("Configuration error: {message}")]
    Configuration { message: String },

    #[error("Key generation error: {message}")]
    KeyGeneration { message: String },

    #[error("Key retrieval error: {message}")]
    KeyRetrieval { message: String },

    #[error("Access control error: {message}")]
    AccessControl { message: String },

    #[error("Storage error: {message}")]
    Storage { message: String },

    #[error("Network error: {message}")]
    Network { message: String },

    #[error("Authentication error: {message}")]
    Authentication { message: String },

    #[error("Validation error: {message}")]
    Validation { message: String },

    #[error("Internal error: {message}")]
    Internal { message: String },
}

impl NebulaError {
    /// Create a configuration error
    pub fn configuration<S: Into<String>>(message: S) -> Self {
        Self::Configuration {
            message: message.into(),
        }
    }

    /// Create a key generation error
    pub fn key_generation<S: Into<String>>(message: S) -> Self {
        Self::KeyGeneration {
            message: message.into(),
        }
    }

    /// Create a key retrieval error
    pub fn key_retrieval<S: Into<String>>(message: S) -> Self {
        Self::KeyRetrieval {
            message: message.into(),
        }
    }

    /// Create an access control error
    pub fn access_control<S: Into<String>>(message: S) -> Self {
        Self::AccessControl {
            message: message.into(),
        }
    }

    /// Create a storage error
    pub fn storage<S: Into<String>>(message: S) -> Self {
        Self::Storage {
            message: message.into(),
        }
    }

    /// Create a network error
    pub fn network<S: Into<String>>(message: S) -> Self {
        Self::Network {
            message: message.into(),
        }
    }

    /// Create an authentication error
    pub fn authentication<S: Into<String>>(message: S) -> Self {
        Self::Authentication {
            message: message.into(),
        }
    }

    /// Create a validation error
    pub fn validation<S: Into<String>>(message: S) -> Self {
        Self::Validation {
            message: message.into(),
        }
    }

    /// Create an internal error
    pub fn internal<S: Into<String>>(message: S) -> Self {
        Self::Internal {
            message: message.into(),
        }
    }

    /// Get the error code for HTTP responses
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Configuration { .. } => "CONFIGURATION_ERROR",
            Self::KeyGeneration { .. } => "KEY_GENERATION_ERROR",
            Self::KeyRetrieval { .. } => "KEY_RETRIEVAL_ERROR",
            Self::AccessControl { .. } => "ACCESS_CONTROL_ERROR",
            Self::Storage { .. } => "STORAGE_ERROR",
            Self::Network { .. } => "NETWORK_ERROR",
            Self::Authentication { .. } => "AUTHENTICATION_ERROR",
            Self::Validation { .. } => "VALIDATION_ERROR",
            Self::Internal { .. } => "INTERNAL_ERROR",
        }
    }
}

// Conversions from common error types
impl From<anyhow::Error> for NebulaError {
    fn from(err: anyhow::Error) -> Self {
        Self::internal(err.to_string())
    }
}

impl From<serde_json::Error> for NebulaError {
    fn from(err: serde_json::Error) -> Self {
        Self::validation(format!("JSON serialization error: {}", err))
    }
}

impl From<std::env::VarError> for NebulaError {
    fn from(err: std::env::VarError) -> Self {
        Self::configuration(format!("Environment variable error: {}", err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestAssertions;
    use serde_json;
    use std::env::VarError;

    #[test]
    fn test_error_construction_helpers() {
        let config_err = NebulaError::configuration("Invalid config file");
        assert_eq!(config_err.error_code(), "CONFIGURATION_ERROR");
        assert!(config_err.to_string().contains("Invalid config file"));

        let key_gen_err = NebulaError::key_generation("Key generation failed");
        assert_eq!(key_gen_err.error_code(), "KEY_GENERATION_ERROR");
        assert!(key_gen_err.to_string().contains("Key generation failed"));

        let key_ret_err = NebulaError::key_retrieval("Key not found");
        assert_eq!(key_ret_err.error_code(), "KEY_RETRIEVAL_ERROR");
        assert!(key_ret_err.to_string().contains("Key not found"));

        let access_err = NebulaError::access_control("Unauthorized access");
        assert_eq!(access_err.error_code(), "ACCESS_CONTROL_ERROR");
        assert!(access_err.to_string().contains("Unauthorized access"));

        let storage_err = NebulaError::storage("Database connection failed");
        assert_eq!(storage_err.error_code(), "STORAGE_ERROR");
        assert!(storage_err
            .to_string()
            .contains("Database connection failed"));

        let network_err = NebulaError::network("Network timeout");
        assert_eq!(network_err.error_code(), "NETWORK_ERROR");
        assert!(network_err.to_string().contains("Network timeout"));

        let auth_err = NebulaError::authentication("Invalid token");
        assert_eq!(auth_err.error_code(), "AUTHENTICATION_ERROR");
        assert!(auth_err.to_string().contains("Invalid token"));

        let validation_err = NebulaError::validation("Invalid input format");
        assert_eq!(validation_err.error_code(), "VALIDATION_ERROR");
        assert!(validation_err.to_string().contains("Invalid input format"));

        let internal_err = NebulaError::internal("Unexpected panic");
        assert_eq!(internal_err.error_code(), "INTERNAL_ERROR");
        assert!(internal_err.to_string().contains("Unexpected panic"));
    }

    #[test]
    fn test_error_code_mapping() {
        // Test all error variants have correct error codes
        let test_cases = [
            (
                NebulaError::Configuration {
                    message: "test".to_string(),
                },
                "CONFIGURATION_ERROR",
            ),
            (
                NebulaError::KeyGeneration {
                    message: "test".to_string(),
                },
                "KEY_GENERATION_ERROR",
            ),
            (
                NebulaError::KeyRetrieval {
                    message: "test".to_string(),
                },
                "KEY_RETRIEVAL_ERROR",
            ),
            (
                NebulaError::AccessControl {
                    message: "test".to_string(),
                },
                "ACCESS_CONTROL_ERROR",
            ),
            (
                NebulaError::Storage {
                    message: "test".to_string(),
                },
                "STORAGE_ERROR",
            ),
            (
                NebulaError::Network {
                    message: "test".to_string(),
                },
                "NETWORK_ERROR",
            ),
            (
                NebulaError::Authentication {
                    message: "test".to_string(),
                },
                "AUTHENTICATION_ERROR",
            ),
            (
                NebulaError::Validation {
                    message: "test".to_string(),
                },
                "VALIDATION_ERROR",
            ),
            (
                NebulaError::Internal {
                    message: "test".to_string(),
                },
                "INTERNAL_ERROR",
            ),
        ];

        for (error, expected_code) in test_cases {
            assert_eq!(error.error_code(), expected_code);
        }
    }

    #[test]
    fn test_error_serialization() {
        let error = NebulaError::configuration("Test configuration error");
        TestAssertions::assert_json_round_trip(&error);

        // Test serialization structure
        let json_str = serde_json::to_string(&error).expect("Failed to serialize");
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("Failed to parse");

        assert_eq!(parsed["error_type"], "Configuration");
        assert_eq!(parsed["details"]["message"], "Test configuration error");
    }

    #[test]
    fn test_all_error_variants_serialization() {
        let errors = vec![
            NebulaError::configuration("config error"),
            NebulaError::key_generation("gen error"),
            NebulaError::key_retrieval("ret error"),
            NebulaError::access_control("access error"),
            NebulaError::storage("storage error"),
            NebulaError::network("network error"),
            NebulaError::authentication("auth error"),
            NebulaError::validation("validation error"),
            NebulaError::internal("internal error"),
        ];

        for error in errors {
            TestAssertions::assert_json_round_trip(&error);
        }
    }

    #[test]
    fn test_from_anyhow_error() {
        let anyhow_err = anyhow::anyhow!("This is an anyhow error");
        let nebula_err: NebulaError = anyhow_err.into();

        match nebula_err {
            NebulaError::Internal { ref message } => {
                assert!(message.contains("This is an anyhow error"));
            }
            _ => panic!("Expected Internal error variant"),
        }
        assert_eq!(nebula_err.error_code(), "INTERNAL_ERROR");
    }

    #[test]
    fn test_from_serde_json_error() {
        // Create a JSON deserialization error
        let invalid_json = "{ invalid json }";
        let serde_err: serde_json::Error = serde_json::from_str::<serde_json::Value>(invalid_json)
            .expect_err("Expected JSON parse error");

        let nebula_err: NebulaError = serde_err.into();

        match nebula_err {
            NebulaError::Validation { ref message } => {
                assert!(message.contains("JSON serialization error"));
            }
            _ => panic!("Expected Validation error variant"),
        }
        assert_eq!(nebula_err.error_code(), "VALIDATION_ERROR");
    }

    #[test]
    fn test_from_env_var_error() {
        // Create an environment variable error
        let var_err = VarError::NotPresent;
        let nebula_err: NebulaError = var_err.into();

        match nebula_err {
            NebulaError::Configuration { ref message } => {
                assert!(message.contains("Environment variable error"));
                assert!(message.contains("not found"));
            }
            _ => panic!("Expected Configuration error variant"),
        }
        assert_eq!(nebula_err.error_code(), "CONFIGURATION_ERROR");

        // Test NotUnicode variant
        let not_unicode_err = VarError::NotUnicode("invalid_utf8".into());
        let nebula_err2: NebulaError = not_unicode_err.into();

        match nebula_err2 {
            NebulaError::Configuration { ref message } => {
                assert!(message.contains("Environment variable error"));
            }
            _ => panic!("Expected Configuration error variant"),
        }
    }

    #[test]
    fn test_error_chain_conversion() {
        // Test chaining error conversions
        let result: Result<(), serde_json::Error> = serde_json::from_str("invalid");
        let nebula_result: NebulaResult<()> = result.map_err(NebulaError::from);

        assert!(nebula_result.is_err());
        let err = nebula_result.unwrap_err();
        assert_eq!(err.error_code(), "VALIDATION_ERROR");
    }

    #[test]
    fn test_error_message_content() {
        let specific_message = "Very specific error details with numbers 12345";
        let error = NebulaError::network(specific_message);

        assert!(error.to_string().contains(specific_message));
        assert!(error.to_string().contains("Network error"));

        // Test that message is preserved through serialization
        let json = serde_json::to_string(&error).unwrap();
        let deserialized: NebulaError = serde_json::from_str(&json).unwrap();
        assert!(deserialized.to_string().contains(specific_message));
    }

    #[test]
    fn test_string_conversion_types() {
        // Test that constructor accepts different string types
        let owned_string = String::from("owned string error");
        let error1 = NebulaError::storage(owned_string);
        assert!(error1.to_string().contains("owned string error"));

        let str_ref = "string reference error";
        let error2 = NebulaError::storage(str_ref);
        assert!(error2.to_string().contains("string reference error"));

        let format_result = format!("formatted error {}", 42);
        let error3 = NebulaError::storage(format_result);
        assert!(error3.to_string().contains("formatted error 42"));
    }

    #[test]
    fn test_nebula_result_type_alias() {
        // Test that NebulaResult works as expected
        let success_result: NebulaResult<i32> = Ok(42);
        assert_eq!(success_result.unwrap(), 42);

        let error_result: NebulaResult<i32> = Err(NebulaError::internal("test error"));
        assert!(error_result.is_err());

        let error = error_result.unwrap_err();
        assert_eq!(error.error_code(), "INTERNAL_ERROR");
    }

    #[test]
    fn test_error_equality_and_cloning() {
        let error1 = NebulaError::validation("same message");
        let error2 = error1.clone();

        // Errors should be equal if they have same variant and message
        assert_eq!(error1.to_string(), error2.to_string());
        assert_eq!(error1.error_code(), error2.error_code());

        // Test serialized form is also equal
        let json1 = serde_json::to_string(&error1).unwrap();
        let json2 = serde_json::to_string(&error2).unwrap();
        assert_eq!(json1, json2);
    }

    #[test]
    fn test_error_debug_format() {
        let error = NebulaError::authentication("debug test message");
        let debug_str = format!("{:?}", error);

        // Debug format should contain variant name and message
        assert!(debug_str.contains("Authentication"));
        assert!(debug_str.contains("debug test message"));
    }
}

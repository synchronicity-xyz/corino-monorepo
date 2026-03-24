//! Configuration utilities and environment helpers

use crate::errors::{NebulaError, NebulaResult};
use std::env;
use std::str::FromStr;

/// Load environment file using dotenvy
pub fn load_env() -> NebulaResult<()> {
    dotenvy::dotenv().ok();
    Ok(())
}

/// Get an environment variable or return a default value
pub fn env_var_or_default<T>(key: &str, default: T) -> T
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Get a required environment variable
pub fn env_var_required<T>(key: &str) -> NebulaResult<T>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    env::var(key)
        .map_err(|_| {
            NebulaError::configuration(format!("Missing required environment variable: {}", key))
        })?
        .parse()
        .map_err(|e| NebulaError::configuration(format!("Invalid value for {}: {}", key, e)))
}

/// Get an optional environment variable
pub fn env_var_optional<T>(key: &str) -> NebulaResult<Option<T>>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(key) {
        Ok(value) => value
            .parse()
            .map(Some)
            .map_err(|e| NebulaError::configuration(format!("Invalid value for {}: {}", key, e))),
        Err(_) => Ok(None),
    }
}

/// Validate that a value is within an allowed set
pub fn validate_enum_value<T: AsRef<str>>(
    value: &T,
    allowed: &[&str],
    field_name: &str,
) -> NebulaResult<()> {
    if allowed.contains(&value.as_ref()) {
        Ok(())
    } else {
        Err(NebulaError::validation(format!(
            "Invalid value '{}' for {}. Allowed values: {:?}",
            value.as_ref(),
            field_name,
            allowed
        )))
    }
}

/// Validate that a numeric value is within a range
pub fn validate_range<T: PartialOrd + std::fmt::Display>(
    value: &T,
    min: T,
    max: T,
    field_name: &str,
) -> NebulaResult<()> {
    if *value >= min && *value <= max {
        Ok(())
    } else {
        Err(NebulaError::validation(format!(
            "Value {} for {} is out of range [{}, {}]",
            value, field_name, min, max
        )))
    }
}

/// Common configuration validation for Lit Protocol networks
pub fn validate_lit_network(network: &str) -> NebulaResult<()> {
    validate_enum_value(
        &network,
        &["datil", "datil-dev", "datil-test"],
        "LIT_NETWORK",
    )
}

/// Common configuration validation for blockchain chains
pub fn validate_chain(chain: &str) -> NebulaResult<()> {
    validate_enum_value(
        &chain,
        &[
            "ethereum",
            "sepolia",
            "base",
            "baseSepolia",
            "polygon",
            "mumbai",
            "bsc",
            "bscTestnet",
            "avalanche",
            "fuji",
        ],
        "CHAIN",
    )
}

/// Parse a duration from milliseconds string
pub fn parse_duration_ms(value: &str) -> NebulaResult<std::time::Duration> {
    value
        .parse::<u64>()
        .map(std::time::Duration::from_millis)
        .map_err(|e| NebulaError::configuration(format!("Invalid duration: {}", e)))
}

/// Parse a port number
pub fn parse_port(value: &str) -> NebulaResult<u16> {
    value
        .parse::<u16>()
        .map_err(|e| NebulaError::configuration(format!("Invalid port number: {}", e)))
}

/// Parse a boolean value from various string representations
pub fn parse_bool(value: &str) -> NebulaResult<bool> {
    match value.to_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        _ => Err(NebulaError::configuration(format!(
            "Invalid boolean value: {}. Use true/false, 1/0, yes/no, or on/off",
            value
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestAssertions, TestEnvHelper};
    use std::time::Duration;

    #[test]
    fn test_load_env() {
        // Should not panic and return Ok even if no .env file exists
        let result = load_env();
        assert!(result.is_ok());
    }

    #[test]
    fn test_env_var_or_default() {
        TestEnvHelper::cleanup_test_env();

        // Test default value when env var doesn't exist
        let default_int = env_var_or_default("NONEXISTENT_VAR", 42);
        assert_eq!(default_int, 42);

        let default_string = env_var_or_default("NONEXISTENT_STRING", "default".to_string());
        assert_eq!(default_string, "default");

        // Test with existing env var
        TestEnvHelper::set_test_var("TEST_NUMBER", "123");
        let parsed_int = env_var_or_default("TEST_NUMBER", 999);
        assert_eq!(parsed_int, 123);

        TestEnvHelper::set_test_var("TEST_STRING", "actual_value");
        let parsed_string = env_var_or_default("TEST_STRING", "default".to_string());
        assert_eq!(parsed_string, "actual_value");

        // Test with invalid value (should return default)
        TestEnvHelper::set_test_var("TEST_INVALID_INT", "not_a_number");
        let invalid_int = env_var_or_default("TEST_INVALID_INT", 999);
        assert_eq!(invalid_int, 999);

        TestEnvHelper::cleanup_test_env();
    }

    #[test]
    fn test_env_var_required_success() {
        TestEnvHelper::cleanup_test_env();

        TestEnvHelper::set_test_var("REQUIRED_INT", "456");
        let result: NebulaResult<i32> = env_var_required("REQUIRED_INT");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 456);

        TestEnvHelper::set_test_var("REQUIRED_STRING", "required_value");
        let result: NebulaResult<String> = env_var_required("REQUIRED_STRING");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "required_value");

        TestEnvHelper::cleanup_test_env();
    }

    #[test]
    fn test_env_var_required_missing() {
        TestEnvHelper::cleanup_test_env();

        let result: NebulaResult<String> = env_var_required("DEFINITELY_MISSING_VAR");
        assert!(result.is_err());

        let error = result.unwrap_err();
        assert!(error
            .to_string()
            .contains("Missing required environment variable"));
        assert!(error.to_string().contains("DEFINITELY_MISSING_VAR"));
        assert_eq!(error.error_code(), "CONFIGURATION_ERROR");
    }

    #[test]
    fn test_validate_lit_network() {
        // Test valid networks
        let valid_networks = ["datil", "datil-dev", "datil-test"];
        for network in valid_networks {
            let result = validate_lit_network(network);
            assert!(result.is_ok(), "Network {} should be valid", network);
        }

        // Test invalid network
        let result = validate_lit_network("invalid-network");
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(error
            .to_string()
            .contains("Invalid value 'invalid-network' for LIT_NETWORK"));
        assert!(error.to_string().contains("datil"));
    }

    #[test]
    fn test_validate_chain() {
        // Test valid chains
        let valid_chains = [
            "ethereum",
            "sepolia",
            "base",
            "baseSepolia",
            "polygon",
            "mumbai",
            "bsc",
            "bscTestnet",
            "avalanche",
            "fuji",
        ];
        for chain in valid_chains {
            let result = validate_chain(chain);
            assert!(result.is_ok(), "Chain {} should be valid", chain);
        }

        // Test invalid chain
        let result = validate_chain("invalid-chain");
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(error
            .to_string()
            .contains("Invalid value 'invalid-chain' for CHAIN"));
    }

    #[test]
    fn test_parse_duration_ms() {
        // Test valid durations
        let result = parse_duration_ms("5000");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Duration::from_millis(5000));

        let result = parse_duration_ms("0");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Duration::from_millis(0));

        // Test invalid duration
        let result = parse_duration_ms("not_a_number");
        assert!(result.is_err());
        let error = result.unwrap_err();
        assert!(error.to_string().contains("Invalid duration"));
        assert_eq!(error.error_code(), "CONFIGURATION_ERROR");
    }

    #[test]
    fn test_parse_bool_true_values() {
        let true_values = [
            "true", "TRUE", "True", "1", "yes", "YES", "Yes", "on", "ON", "On",
        ];
        for value in true_values {
            let result = parse_bool(value);
            assert!(result.is_ok(), "Value '{}' should parse to true", value);
            assert_eq!(result.unwrap(), true);
        }
    }

    #[test]
    fn test_parse_bool_false_values() {
        let false_values = [
            "false", "FALSE", "False", "0", "no", "NO", "No", "off", "OFF", "Off",
        ];
        for value in false_values {
            let result = parse_bool(value);
            assert!(result.is_ok(), "Value '{}' should parse to false", value);
            assert_eq!(result.unwrap(), false);
        }
    }

    #[test]
    fn test_parse_bool_invalid_values() {
        let invalid_values = ["maybe", "2", "invalid", "", "TRUE "];
        for value in invalid_values {
            let result = parse_bool(value);
            assert!(result.is_err(), "Value '{}' should be invalid", value);
            let error = result.unwrap_err();
            assert!(error.to_string().contains("Invalid boolean value"));
            assert!(error
                .to_string()
                .contains("Use true/false, 1/0, yes/no, or on/off"));
            assert_eq!(error.error_code(), "CONFIGURATION_ERROR");
        }
    }
}

//! Access control condition builders for Lit Protocol
//!
//! This module provides utilities for creating Lit Protocol access control conditions
//! for various scenarios including TEE contract checks and multi-condition logic.

use serde_json::{json, Value};

/// Create TEE contract access control condition
///
/// This creates a Lit Protocol access control condition that calls
/// `isTeeActive(address)` on the TeeManagement contract.
///
/// # Arguments
/// * `contract_address` - TeeManagement contract address on Sepolia
///
/// # Returns
/// A JSON Value containing the access control condition array
///
/// # Example
/// ```
/// use nebula_kms::lit::create_tee_access_control_condition;
///
/// let condition = create_tee_access_control_condition(
///     "0xfad92cd9af27e200a81102fa64a83c9e57104f3c"
/// );
/// ```
pub fn create_tee_access_control_condition(contract_address: &str) -> Value {
    json!([{
        "condition_type": "evmContract",
        "contract_address": contract_address,
        "function_name": "isTeeActive",
        "function_params": [":userAddress"],
        "function_abi": {
            "inputs": [{"name": "taddress", "type": "address"}],
            "name": "isTeeActive",
            "outputs": [{"name": "", "type": "bool"}],
            "stateMutability": "view",
            "type": "function"
        },
        "chain": "sepolia",
        "return_value_test": {"comparator": "=", "value": true}
    }])
}

/// Combine multiple access control conditions with AND operator
///
/// # Arguments
/// * `conditions` - Vector of access control conditions to combine
///
/// # Returns
/// Combined condition array with AND operators
///
/// # Example
/// ```
/// use nebula_kms::lit::combine_conditions_with_and;
/// use serde_json::json;
///
/// let condition1 = json!({"condition_type": "evmBasic", "chain": "ethereum"});
/// let condition2 = json!({"condition_type": "evmBasic", "chain": "sepolia"});
/// let combined = combine_conditions_with_and(vec![condition1, condition2]);
/// ```
pub fn combine_conditions_with_and(conditions: Vec<Value>) -> Value {
    if conditions.is_empty() {
        return json!([]);
    }

    if conditions.len() == 1 {
        return conditions[0].clone();
    }

    let mut result = Vec::new();
    let total_conditions = conditions.len();

    for (i, condition) in conditions.into_iter().enumerate() {
        result.push(condition);
        // Add AND operator after each condition except the last
        if i < total_conditions - 1 {
            result.push(json!({"operator": "and"}));
        }
    }

    json!(result)
}

/// Combine multiple access control conditions with OR operator
///
/// # Arguments
/// * `conditions` - Vector of access control conditions to combine
///
/// # Returns
/// Combined condition array with OR operators
///
/// # Example
/// ```
/// use nebula_kms::lit::combine_conditions_with_or;
/// use serde_json::json;
///
/// let condition1 = json!({"condition_type": "evmBasic", "chain": "ethereum"});
/// let condition2 = json!({"condition_type": "evmBasic", "chain": "sepolia"});
/// let combined = combine_conditions_with_or(vec![condition1, condition2]);
/// ```
pub fn combine_conditions_with_or(conditions: Vec<Value>) -> Value {
    if conditions.is_empty() {
        return json!([]);
    }

    if conditions.len() == 1 {
        return conditions[0].clone();
    }

    let mut result = Vec::new();
    let total_conditions = conditions.len();

    for (i, condition) in conditions.into_iter().enumerate() {
        result.push(condition);
        // Add OR operator after each condition except the last
        if i < total_conditions - 1 {
            result.push(json!({"operator": "or"}));
        }
    }

    json!(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_tee_access_control_condition() {
        let contract_addr = "0xfad92cd9af27e200a81102fa64a83c9e57104f3c";
        let condition = create_tee_access_control_condition(contract_addr);

        assert!(condition.is_array());
        let arr = condition.as_array().unwrap();
        assert_eq!(arr.len(), 1);

        let cond = &arr[0];
        assert_eq!(cond["condition_type"], "evmContract");
        assert_eq!(cond["contract_address"], contract_addr);
        assert_eq!(cond["function_name"], "isTeeActive");
        assert_eq!(cond["chain"], "sepolia");
    }

    #[test]
    fn test_combine_conditions_with_and() {
        let cond1 = json!({"type": "test1"});
        let cond2 = json!({"type": "test2"});

        let combined = combine_conditions_with_and(vec![cond1.clone(), cond2.clone()]);
        let arr = combined.as_array().unwrap();

        assert_eq!(arr.len(), 3); // cond1, operator, cond2
        assert_eq!(arr[0], cond1);
        assert_eq!(arr[1]["operator"], "and");
        assert_eq!(arr[2], cond2);
    }

    #[test]
    fn test_combine_conditions_with_or() {
        let cond1 = json!({"type": "test1"});
        let cond2 = json!({"type": "test2"});

        let combined = combine_conditions_with_or(vec![cond1.clone(), cond2.clone()]);
        let arr = combined.as_array().unwrap();

        assert_eq!(arr.len(), 3); // cond1, operator, cond2
        assert_eq!(arr[0], cond1);
        assert_eq!(arr[1]["operator"], "or");
        assert_eq!(arr[2], cond2);
    }

    #[test]
    fn test_combine_empty_conditions() {
        let combined = combine_conditions_with_and(vec![]);
        assert!(combined.is_array());
        assert_eq!(combined.as_array().unwrap().len(), 0);
    }

    #[test]
    fn test_combine_single_condition() {
        let cond = json!({"type": "test"});
        let combined = combine_conditions_with_and(vec![cond.clone()]);
        assert_eq!(combined, cond);
    }
}

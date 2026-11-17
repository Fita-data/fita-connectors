//! Small questions about JSON Schemas, shared by the spec and discover checks.

use std::collections::BTreeSet;

use serde_json::Value;

/// The types a schema declares with `type`, a string or a list.
pub fn declared_types(schema: &Value) -> Vec<String> {
    match &schema["type"] {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

/// The declared types plus those of its `anyOf` and `oneOf` branches.
pub fn possible_types(schema: &Value) -> BTreeSet<String> {
    let mut types: BTreeSet<String> = declared_types(schema).into_iter().collect();
    for key in ["anyOf", "oneOf"] {
        for branch in schema[key].as_array().into_iter().flatten() {
            types.extend(possible_types(branch));
        }
    }
    types
}

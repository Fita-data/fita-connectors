//! S008: the options of a `oneOf` need a common property with a constant value, so the UI can
//! tell them apart.

use serde_json::Value;

use crate::finding::Finding;
use crate::spec_source::SpecLocator;

/// Property names of an option that hold a constant: `const`, or an `enum` with one value.
fn constant_properties(option: &Value) -> Vec<&str> {
    option["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, p)| {
            p.get("const").is_some() || p["enum"].as_array().is_some_and(|e| e.len() == 1)
        })
        .map(|(k, _)| k.as_str())
        .collect()
}

/// Whether every option has a constant property with the same name.
pub fn has_discriminator(options: &[Value]) -> bool {
    let mut sets = options.iter().map(constant_properties);
    let Some(first) = sets.next() else {
        return false;
    };
    let common = sets.fold(first, |common, next| {
        common.into_iter().filter(|k| next.contains(k)).collect()
    });
    !common.is_empty()
}

pub fn check(locator: &SpecLocator, options: &[Value], pointer: &str) -> Option<Finding> {
    (!has_discriminator(options)).then(|| {
        Finding::warning("S008", format!("The options of `{pointer}` have no common const property"))
            .key(pointer.to_string())
            .location(locator.at(pointer))
            .manual("Give every option a property with the same name and a different const value, like \"storage\": {\"const\": \"S3\"}.")
    })
}

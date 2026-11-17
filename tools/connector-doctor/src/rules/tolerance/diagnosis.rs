//! Why a connector rejected an input, from its error message, and the fix when the reason is a
//! Rust enum that misses values of an official enum.

use regex::Regex;

use crate::protocol::protocol;

/// serde's "unknown variant `x`, expected one of `a`, `b`" in an error text: the value and the
/// values the enum accepts.
pub fn unknown_variant(text: &str) -> Option<(String, Vec<String>)> {
    let re = Regex::new(r"unknown variant `([^`]*)`, expected (.*)").expect("valid regex");
    let caps = re.captures(text)?;
    let tick = Regex::new(r"`([^`]*)`").expect("valid regex");
    let known: Vec<String> = tick
        .captures_iter(&caps[2])
        .map(|c| c[1].to_string())
        .collect();
    (!known.is_empty()).then(|| (caps[1].to_string(), known))
}

/// The official enum that has `value` and all of `known`, and the values the Rust enum misses.
pub fn enum_fix(value: &str, known: &[String]) -> Option<(String, Vec<String>)> {
    protocol().enums().into_iter().find_map(|(name, values)| {
        let matches = values.iter().any(|v| v == value) && known.iter().all(|k| values.contains(k));
        matches.then(|| {
            let missing = values
                .iter()
                .filter(|v| !known.contains(v))
                .cloned()
                .collect();
            (name, missing)
        })
    })
}

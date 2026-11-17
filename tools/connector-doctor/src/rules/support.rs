//! Helpers shared by checks: reading message payloads, and locating Rust declarations.

use serde_json::Value;

use crate::execution::context::Context;
use crate::execution::process::Run;
use crate::finding::{Finding, Location};
use crate::protocol::{normalize, protocol};
use crate::rust::model::RustModel;
use crate::rust::source::ParsedFiles;

/// The payload of a message under its official key, or under a key in another case style (a
/// wire rule reports that separately).
pub fn payload<'a>(message: &'a Value, definition: &str) -> Option<&'a Value> {
    let kind = message.get("type")?.as_str()?;
    let key = protocol().payload_key(definition, kind)?;
    if let Some(v) = message.get(&key) {
        return Some(v);
    }
    message
        .as_object()?
        .iter()
        .find(|(k, _)| *k != "type" && normalize(k) == normalize(&key))
        .map(|(_, v)| v)
}

/// Stream states in a read, in order: (stream name, state message).
pub fn stream_states(run: &Run) -> Vec<(String, &Value)> {
    run.of_type("STATE")
        .into_iter()
        .filter_map(|m| {
            let state = payload(m, "AirbyteMessage")?;
            let stream = payload(state, "AirbyteStateMessage")?;
            let name = stream["stream_descriptor"]["name"].as_str()?.to_string();
            Some((name, state))
        })
        .collect()
}

/// The non-test Rust declarations of the connector and its workspace dependencies.
fn models(ctx: &Context) -> Vec<RustModel> {
    ParsedFiles::load(&ctx.project.rust_files())
        .files
        .iter()
        .map(|(file, ast)| RustModel::of(file, ast))
        .collect()
}

/// Where a field that serializes to `key` is declared, if exactly one does.
pub fn locate_serde_key(ctx: &Context, key: &str) -> Option<Location> {
    let hits: Vec<Location> = models(ctx)
        .into_iter()
        .flat_map(|m| m.fields)
        .filter(|f| !f.in_test && f.serialized == key)
        .map(|f| Location {
            file: ctx.project.relative(&f.file),
            line: Some(f.line),
        })
        .collect();
    match hits.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// Where an enum with exactly these serialized values is declared.
pub fn locate_enum(ctx: &Context, values: &[String]) -> Option<Location> {
    models(ctx)
        .into_iter()
        .flat_map(|m| m.enums)
        .find(|e| !e.in_test && e.accepts_exactly(values))
        .map(|e| Location {
            file: ctx.project.relative(&e.file),
            line: Some(e.line),
        })
}

/// One skipped finding for a rule that could not run.
pub fn skipped(rule: &'static str, reason: &str) -> Finding {
    Finding::skipped(rule, format!("Not checked: {reason}")).key("skipped")
}

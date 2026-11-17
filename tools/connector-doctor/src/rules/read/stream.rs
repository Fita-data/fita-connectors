//! What the read rules need to know about a stream and its records.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::execution::process::Run;
use crate::rules::support::payload;

/// Records of one stream in a run: (message index, record data).
pub type Records = Vec<(usize, Value)>;

/// Records of a run by stream name.
pub fn records_by_stream(run: &Run) -> BTreeMap<String, Records> {
    let mut out: BTreeMap<String, Records> = BTreeMap::new();
    let records = run
        .messages()
        .enumerate()
        .filter(|(_, m)| m["type"] == "RECORD")
        .filter_map(|(i, m)| Some((i, payload(m, "AirbyteMessage")?)));
    for (i, r) in records {
        let name = r["stream"].as_str().unwrap_or("?").to_string();
        out.entry(name).or_default().push((i, r["data"].clone()));
    }
    out
}

pub fn name(stream: &Value) -> &str {
    stream["name"].as_str().unwrap_or("?")
}

pub fn is_resumable(stream: &Value) -> bool {
    stream["is_resumable"] == true
}

pub fn is_incremental(stream: &Value) -> bool {
    stream["supported_sync_modes"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|m| m == "incremental")
}

/// The declared primary key paths, without empty ones.
pub fn pk_paths(stream: &Value) -> Vec<Vec<String>> {
    stream["source_defined_primary_key"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            p.as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str().map(String::from))
                .collect()
        })
        .filter(|p: &Vec<String>| !p.is_empty())
        .collect()
}

/// The primary key values of a record, or `None` when one is missing or null.
pub fn pk_of(data: &Value, paths: &[Vec<String>]) -> Option<Vec<Value>> {
    paths
        .iter()
        .map(|path| {
            let node = path.iter().try_fold(data, |node, part| node.get(part))?;
            (!node.is_null()).then(|| node.clone())
        })
        .collect()
}

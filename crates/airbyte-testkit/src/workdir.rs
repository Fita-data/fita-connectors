//! A temporary directory for the files a connector reads: config, catalog and state.

use std::path::PathBuf;

use serde_json::{json, Value};
use tempfile::TempDir;

/// A temporary directory, removed when dropped.
#[derive(Debug)]
pub struct Workdir {
    dir: TempDir,
}

impl Default for Workdir {
    fn default() -> Self {
        Self::new()
    }
}

impl Workdir {
    pub fn new() -> Self {
        Self {
            dir: TempDir::new().expect("create a temporary directory"),
        }
    }

    /// Path of `name` inside the directory. The file does not have to exist.
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Writes `value` as JSON to `name` and returns its path.
    pub fn write_json(&self, name: &str, value: &Value) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, value.to_string())
            .unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
        path
    }

    /// Writes [`configured_catalog`] for `streams` to `catalog.json` and returns its path.
    pub fn catalog(&self, streams: &[&str]) -> PathBuf {
        self.write_json("catalog.json", &configured_catalog(streams))
    }
}

/// A configured catalog that selects `streams` for a full refresh that overwrites the destination.
pub fn configured_catalog(streams: &[&str]) -> Value {
    let streams: Vec<Value> = streams
        .iter()
        .map(|name| {
            json!({
                "stream": {
                    "name": name,
                    "json_schema": {"type": "object"},
                    "supported_sync_modes": ["full_refresh"]
                },
                "sync_mode": "full_refresh",
                "destination_sync_mode": "overwrite"
            })
        })
        .collect();
    json!({ "streams": streams })
}

//! Loads the files the platform passes to a command: config, configured catalog and state. Every
//! problem is a config error that names the file.

use std::path::Path;

use serde::de::DeserializeOwned;

use crate::{ConfiguredAirbyteCatalog, ConnectorError, Source, StreamStates};

/// The config, parsed and validated by the source.
pub(crate) fn config<S: Source>(source: &S, path: &Path) -> Result<S::Config, ConnectorError> {
    let config = json(path, "config")?;
    source.validate(&config)?;
    Ok(config)
}

pub(crate) fn catalog(path: &Path) -> Result<ConfiguredAirbyteCatalog, ConnectorError> {
    json(path, "catalog")
}

/// The state of each stream. Without a state file every stream starts from the beginning.
pub(crate) fn state(path: Option<&Path>) -> Result<StreamStates, ConnectorError> {
    let Some(path) = path else {
        return Ok(StreamStates::default());
    };
    StreamStates::from_value(json(path, "state")?)
        .map_err(|e| ConnectorError::config(format!("Invalid state: {e}")))
}

fn json<T: DeserializeOwned>(path: &Path, what: &str) -> Result<T, ConnectorError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        ConnectorError::config(format!("Cannot read {what} file {}: {e}", path.display()))
    })?;
    serde_json::from_str(&text).map_err(|e| ConnectorError::config(format!("Invalid {what}: {e}")))
}

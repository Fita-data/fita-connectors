//! Fake sources for the runner tests.

use std::io::Write;

use airbyte_protocol::*;
use serde::Deserialize;
use serde_json::{json, Value};

use super::stream;

/// A source whose config says which step fails.
pub struct Fake;

#[derive(Deserialize)]
pub struct FakeConfig {
    #[serde(default)]
    fail: String,
}

impl Source for Fake {
    type Config = FakeConfig;

    fn spec(&self) -> Value {
        json!({"type": "object", "properties": {"fail": {"type": "string"}}})
    }

    fn documentation_url(&self) -> Option<String> {
        Some("https://docs.example.com/fake-source".into())
    }

    fn validate(&self, config: &FakeConfig) -> Result<(), ConnectorError> {
        match config.fail.as_str() {
            "validate" => Err(ConnectorError::config("fail must not be validate")),
            _ => Ok(()),
        }
    }

    fn check(&self, config: &FakeConfig) -> Result<(), ConnectorError> {
        match config.fail.as_str() {
            "check" => Err(ConnectorError::config("the fake source is not reachable")),
            _ => Ok(()),
        }
    }

    fn discover(&self, config: &FakeConfig) -> Result<Vec<AirbyteStream>, ConnectorError> {
        match config.fail.as_str() {
            "discover" => Err(ConnectorError::system("discover broke")),
            _ => Ok(vec![stream("users")]),
        }
    }

    /// One record per configured stream, holding the state the runner passed for it.
    fn read<W: Write>(
        &self,
        config: &FakeConfig,
        catalog: &ConfiguredAirbyteCatalog,
        state: &StreamStates,
        out: &mut MessageWriter<W>,
    ) -> Result<(), ConnectorError> {
        for configured in &catalog.streams {
            let name = &configured.stream.name;
            let seen = state.get(name).cloned().unwrap_or(Value::Null);
            out.write(&AirbyteMessage::record(name, json!({ "state": seen })))?;
            if config.fail == "read" {
                return Err(ConnectorError::system("read broke"));
            }
        }
        Ok(())
    }
}

/// A source that keeps the default `validate`.
pub struct Plain;

impl Source for Plain {
    type Config = Value;

    fn spec(&self) -> Value {
        json!({})
    }

    fn check(&self, _: &Value) -> Result<(), ConnectorError> {
        Ok(())
    }

    fn discover(&self, _: &Value) -> Result<Vec<AirbyteStream>, ConnectorError> {
        Ok(Vec::new())
    }

    fn read<W: Write>(
        &self,
        _: &Value,
        _: &ConfiguredAirbyteCatalog,
        _: &StreamStates,
        _: &mut MessageWriter<W>,
    ) -> Result<(), ConnectorError> {
        Ok(())
    }
}

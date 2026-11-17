//! The state Airbyte passes back to `read`, as the last state of each stream.

use std::collections::HashMap;

use serde_json::Value;

use crate::StateMessage;

/// The state of each stream, keyed by stream name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StreamStates {
    by_stream: HashMap<String, Value>,
}

impl StreamStates {
    /// Reads the content of a state file. From a list of state messages it keeps the state of each
    /// STREAM entry. GLOBAL entries and the legacy single object hold no stream state, so they are
    /// ignored and those streams start from the beginning.
    pub fn from_value(value: Value) -> Result<Self, serde_json::Error> {
        if value.is_object() {
            return Ok(Self::default());
        }
        let messages: Vec<StateMessage> = serde_json::from_value(value)?;
        let by_stream = messages
            .into_iter()
            .filter_map(|m| m.stream)
            .filter_map(|s| Some((s.stream_descriptor.name, s.stream_state?)))
            .collect();
        Ok(Self { by_stream })
    }

    /// The state of `stream`, if Airbyte passed one.
    pub fn get(&self, stream: &str) -> Option<&Value> {
        self.by_stream.get(stream)
    }
}

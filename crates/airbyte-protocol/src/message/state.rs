//! STATE: a checkpoint a read can resume from.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateMessage {
    #[serde(rename = "type")]
    pub state_type: StateType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<StreamState>,
    /// What the source emitted since its previous state, for the platform to check.
    #[serde(
        default,
        rename = "sourceStats",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_stats: Option<StateStats>,
}

impl StateMessage {
    pub fn stream(name: impl Into<String>, stream_state: Value) -> Self {
        Self {
            state_type: StateType::Stream,
            stream: Some(StreamState {
                stream_descriptor: StreamDescriptor {
                    name: name.into(),
                    namespace: None,
                },
                stream_state: Some(stream_state),
            }),
            source_stats: None,
        }
    }
}

/// Counts carried by a state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateStats {
    /// Records of the stream emitted since its previous state. A double in the protocol.
    #[serde(rename = "recordCount")]
    pub record_count: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StateType {
    Stream,
    Global,
    Legacy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamState {
    pub stream_descriptor: StreamDescriptor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_state: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamDescriptor {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
}

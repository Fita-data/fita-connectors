//! A small protocol crate with the same bugs the real one had.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AirbyteMessage {
    Spec { spec: Spec },
    ConnectionStatus { connection_status: ConnectionStatus },
    Catalog { catalog: Catalog },
    Record { record: Record },
    State { state: Value },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub connection_specification: Value,
    pub documentation_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectionStatus {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub streams: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub stream: String,
    pub data: Value,
    pub emitted_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncMode {
    FullRefresh,
    Incremental,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DestinationSyncMode {
    Append,
    Overwrite,
    AppendDedup,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfiguredCatalog {
    pub streams: Vec<ConfiguredStream>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfiguredStream {
    pub stream: StreamName,
    pub sync_mode: SyncMode,
    pub destination_sync_mode: Option<DestinationSyncMode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamName {
    pub name: String,
}

pub fn emit(message: &AirbyteMessage) {
    println!("{}", serde_json::to_string(message).expect("serializable"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_status_shape() {
        let m = AirbyteMessage::ConnectionStatus {
            connection_status: ConnectionStatus {
                status: "FAILED".into(),
                message: None,
            },
        };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["connection_status"]["status"], "FAILED");
    }
}

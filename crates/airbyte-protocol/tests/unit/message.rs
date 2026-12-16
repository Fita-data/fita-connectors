//! The message types serialize to the shapes the connectors in this repository emit. The official
//! schema is checked in tests/official_schema.rs.

use airbyte_protocol::*;
use serde_json::{json, Value};

fn to_line(message: &AirbyteMessage) -> String {
    let mut writer = MessageWriter::new(Vec::new());
    writer.write(message).unwrap();
    String::from_utf8(writer.into_inner()).unwrap()
}

#[test]
fn spec_uses_camel_case_fields() {
    let line = to_line(&AirbyteMessage::spec(json!({"type": "object"})));
    assert_eq!(
        line.trim_end(),
        r#"{"type":"SPEC","spec":{"connectionSpecification":{"type":"object"}}}"#
    );
}

#[test]
fn connection_status_shape() {
    let value: Value =
        serde_json::from_str(&to_line(&AirbyteMessage::connection_failed("no file"))).unwrap();
    assert_eq!(
        value,
        json!({"type": "CONNECTION_STATUS", "connectionStatus": {"status": "FAILED", "message": "no file"}})
    );
}

#[test]
fn state_shape() {
    let value: Value = serde_json::from_str(&to_line(&AirbyteMessage::stream_state(
        "Sheet1",
        json!({"last_row": 10}),
    )))
    .unwrap();
    assert_eq!(
        value,
        json!({
            "type": "STATE",
            "state": {
                "type": "STREAM",
                "stream": {
                    "stream_descriptor": {"name": "Sheet1"},
                    "stream_state": {"last_row": 10}
                }
            }
        })
    );
}

#[test]
fn trace_error_shape() {
    let value: Value = serde_json::from_str(&to_line(&AirbyteMessage::error(
        FailureType::ConfigError,
        "bad path",
    )))
    .unwrap();
    assert_eq!(value["type"], "TRACE");
    assert_eq!(value["trace"]["type"], "ERROR");
    assert_eq!(value["trace"]["error"]["message"], "bad path");
    assert_eq!(value["trace"]["error"]["failure_type"], "config_error");
}

#[test]
fn every_message_round_trips() {
    let messages = vec![
        AirbyteMessage::spec(json!({})),
        AirbyteMessage::connection_succeeded(),
        AirbyteMessage::catalog(vec![AirbyteStream {
            name: "s".into(),
            json_schema: json!({"type": "object"}),
            supported_sync_modes: vec![SyncMode::FullRefresh],
            source_defined_primary_key: Some(vec![vec!["id".into()]]),
            namespace: None,
            source_defined_cursor: None,
            is_resumable: None,
        }]),
        AirbyteMessage::record("s", json!({"id": 1})),
        AirbyteMessage::stream_state("s", json!({"last_row": 1})),
        AirbyteMessage::log(LogLevel::Warn, "careful"),
        AirbyteMessage::error(FailureType::SystemError, "boom"),
    ];
    for message in messages {
        let back: AirbyteMessage = serde_json::from_str(&to_line(&message)).unwrap();
        assert_eq!(back, message);
    }
}

#[test]
fn reads_configured_catalog() {
    let catalog: ConfiguredAirbyteCatalog = serde_json::from_value(json!({
        "streams": [{
            "stream": {
                "name": "Customers",
                "json_schema": {"type": "object"},
                "supported_sync_modes": ["full_refresh"]
            },
            "sync_mode": "full_refresh",
            "destination_sync_mode": "overwrite"
        }]
    }))
    .unwrap();
    assert_eq!(catalog.streams[0].stream.name, "Customers");
}

#[test]
fn a_state_can_count_the_records_since_the_previous_one() {
    let value: Value = serde_json::from_str(&to_line(&AirbyteMessage::stream_state_with_count(
        "Sheet1",
        json!({"last_row": 10}),
        9,
    )))
    .unwrap();
    assert_eq!(value["state"]["sourceStats"], json!({"recordCount": 9.0}));
    assert_eq!(
        value["state"]["stream"]["stream_state"],
        json!({"last_row": 10})
    );
}

#[test]
fn stream_status_shape() {
    let value: Value = serde_json::from_str(&to_line(&AirbyteMessage::stream_status(
        "Sheet1",
        StreamStatus::Started,
    )))
    .unwrap();
    assert_eq!(value["type"], "TRACE");
    assert_eq!(value["trace"]["type"], "STREAM_STATUS");
    assert!(value["trace"]["emitted_at"].is_number());
    assert_eq!(
        value["trace"]["stream_status"],
        json!({"stream_descriptor": {"name": "Sheet1"}, "status": "STARTED"})
    );
}

#[test]
fn is_resumable_is_written_only_when_set() {
    let mut stream = AirbyteStream {
        name: "Sheet1".into(),
        json_schema: json!({}),
        supported_sync_modes: vec![SyncMode::FullRefresh],
        source_defined_primary_key: None,
        namespace: None,
        source_defined_cursor: None,
        is_resumable: None,
    };
    let line = to_line(&AirbyteMessage::catalog(vec![stream.clone()]));
    assert!(!line.contains("is_resumable"), "{line}");
    stream.is_resumable = Some(true);
    let value: Value =
        serde_json::from_str(&to_line(&AirbyteMessage::catalog(vec![stream]))).unwrap();
    assert_eq!(value["catalog"]["streams"][0]["is_resumable"], true);
}

//! The types agree with the official Airbyte protocol, not just with themselves: every message
//! is checked against the official schema bundled with connector-doctor
//! (`tools/connector-doctor/schema/airbyte_protocol.json`), with the same strict rules the doctor
//! applies to connector output.

use airbyte_protocol::*;
use connector_doctor::protocol::protocol;
use serde_json::{json, Value};

/// One message of every kind, with every optional field set, so every key we can write is seen.
fn every_message() -> Vec<AirbyteMessage> {
    let mut messages = vec![
        AirbyteMessage::Spec {
            spec: ConnectorSpecification {
                connection_specification: json!({"type": "object"}),
                documentation_url: Some("https://docs.example.com/source".into()),
            },
        },
        AirbyteMessage::connection_succeeded(),
        AirbyteMessage::connection_failed("no file"),
        AirbyteMessage::catalog(vec![AirbyteStream {
            name: "users".into(),
            json_schema: json!({"type": "object"}),
            supported_sync_modes: vec![SyncMode::FullRefresh, SyncMode::Incremental],
            source_defined_primary_key: Some(vec![vec!["id".into()]]),
            namespace: Some("shop".into()),
            source_defined_cursor: Some(true),
            is_resumable: Some(true),
        }]),
        AirbyteMessage::Record {
            record: RecordMessage {
                stream: "users".into(),
                data: json!({"id": 1}),
                emitted_at: 1,
                namespace: Some("shop".into()),
            },
        },
        AirbyteMessage::stream_state("users", json!({"offset": 1})),
        AirbyteMessage::stream_state_with_count("users", json!({"offset": 2}), 1),
        AirbyteMessage::State {
            state: StateMessage {
                state_type: StateType::Stream,
                stream: Some(StreamState {
                    stream_descriptor: StreamDescriptor {
                        name: "users".into(),
                        namespace: Some("shop".into()),
                    },
                    stream_state: None,
                }),
                source_stats: Some(StateStats { record_count: 0.0 }),
            },
        },
        AirbyteMessage::Trace {
            trace: TraceMessage {
                trace_type: TraceType::Error,
                emitted_at: 1.0,
                error: Some(ErrorTrace {
                    message: "boom".into(),
                    internal_message: Some("internal".into()),
                    stack_trace: Some("at main".into()),
                    failure_type: Some(FailureType::TransientError),
                }),
                stream_status: None,
            },
        },
    ];
    for status in [
        StreamStatus::Started,
        StreamStatus::Running,
        StreamStatus::Complete,
        StreamStatus::Incomplete,
    ] {
        messages.push(AirbyteMessage::stream_status("users", status));
    }
    for level in [
        LogLevel::Fatal,
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ] {
        messages.push(AirbyteMessage::Log {
            log: LogMessage {
                level,
                message: "careful".into(),
                stack_trace: Some("at main".into()),
            },
        });
    }
    for failure in [FailureType::SystemError, FailureType::ConfigError] {
        messages.push(AirbyteMessage::error(failure, "boom"));
    }
    messages
}

fn to_value(message: &AirbyteMessage) -> Value {
    let mut writer = MessageWriter::new(Vec::new());
    writer.write(message).unwrap();
    serde_json::from_slice(&writer.into_inner()).unwrap()
}

#[test]
fn every_key_we_write_is_an_official_key() {
    for message in every_message() {
        let value = to_value(&message);
        let unknown = protocol().unknown_keys("AirbyteMessage", &value);
        assert!(unknown.is_empty(), "{value}\nunknown keys: {unknown:?}");
        let errors = protocol().validate("AirbyteMessage", &value);
        assert!(errors.is_empty(), "{value}\n{errors:?}");
    }
}

#[test]
fn every_payload_is_under_the_official_key_for_its_type() {
    for message in every_message() {
        let value = to_value(&message);
        let kind = value["type"].as_str().unwrap();
        let official = protocol()
            .payload_key("AirbyteMessage", kind)
            .unwrap_or_else(|| panic!("the official schema has no payload key for {kind}"));
        assert!(
            value.get(&official).is_some_and(Value::is_object),
            "{kind} must carry its payload under `{official}`: {value}"
        );
    }
}

#[test]
fn connection_status_is_under_connection_status_in_camel_case() {
    let official = protocol()
        .payload_key("AirbyteMessage", "CONNECTION_STATUS")
        .unwrap();
    assert_eq!(official, "connectionStatus");
    let value = to_value(&AirbyteMessage::connection_failed("no file"));
    assert_eq!(
        value,
        json!({"type": "CONNECTION_STATUS", "connectionStatus": {"status": "FAILED", "message": "no file"}})
    );
    let back: AirbyteMessage = serde_json::from_value(value).unwrap();
    assert_eq!(back, AirbyteMessage::connection_failed("no file"));
}

/// Every value the official protocol allows in what a source reads: the configured catalog and
/// the state.
#[test]
fn every_official_input_value_is_accepted() {
    for mode in protocol().enum_values("DestinationSyncMode") {
        let stream = json!({
            "stream": {"name": "users", "json_schema": {}, "supported_sync_modes": ["full_refresh"]},
            "sync_mode": "full_refresh",
            "destination_sync_mode": mode
        });
        let catalog = json!({ "streams": [stream] });
        let parsed: Result<ConfiguredAirbyteCatalog, _> = serde_json::from_value(catalog);
        assert!(parsed.is_ok(), "destination_sync_mode {mode}: {parsed:?}");
    }
    for mode in protocol().enum_values("SyncMode") {
        let parsed: Result<SyncMode, _> = serde_json::from_value(json!(mode));
        assert!(parsed.is_ok(), "sync_mode {mode}: {parsed:?}");
    }
    for state_type in protocol().enum_values("AirbyteStateType") {
        let parsed: Result<StateMessage, _> = serde_json::from_value(json!({"type": state_type}));
        assert!(parsed.is_ok(), "state type {state_type}: {parsed:?}");
    }
}

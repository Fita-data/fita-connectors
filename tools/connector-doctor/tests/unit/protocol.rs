use connector_doctor::protocol::{protocol, Protocol};
use serde_json::json;

#[test]
fn the_lenient_schema_accepts_the_wrong_key_but_the_strict_walk_does_not() {
    let p = protocol();
    let bad = json!({"type": "CONNECTION_STATUS", "connection_status": {"status": "SUCCEEDED"}});
    assert!(p.validate("AirbyteMessage", &bad).is_empty());
    let unknown = p.unknown_keys("AirbyteMessage", &bad);
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].key, "connection_status");
    assert_eq!(unknown[0].official.as_deref(), Some("connectionStatus"));
}

#[test]
fn payload_keys() {
    let p = protocol();
    assert_eq!(
        p.payload_key("AirbyteMessage", "CONNECTION_STATUS")
            .as_deref(),
        Some("connectionStatus")
    );
    assert_eq!(
        p.payload_key("AirbyteMessage", "RECORD").as_deref(),
        Some("record")
    );
    assert_eq!(
        p.payload_key("AirbyteTraceMessage", "STREAM_STATUS")
            .as_deref(),
        Some("stream_status")
    );
    assert_eq!(
        p.payload_key("AirbyteStateMessage", "STREAM").as_deref(),
        Some("stream")
    );
    assert_eq!(
        p.payload_key("AirbyteStateMessage", "LEGACY").as_deref(),
        Some("data")
    );
    assert_eq!(p.payload_key("Nope", "X"), None);
}

#[test]
fn nested_unknown_keys_free_form_blobs_and_arrays() {
    let p = protocol();
    let state = json!({
        "type": "STATE",
        "state": {
            "type": "STREAM",
            "stream": {"stream_descriptor": {"name": "s"}, "stream_state": {"anything": 1}},
            "source_stats": {"recordCount": 1.0}
        }
    });
    let unknown = p.unknown_keys("AirbyteMessage", &state);
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert_eq!(unknown[0].parent, "/state");
    assert_eq!(unknown[0].official.as_deref(), Some("sourceStats"));
    let catalog = json!({"type": "CATALOG", "catalog": {"streams": [
        {"name": "s", "json_schema": {}, "supported_sync_modes": ["full_refresh"], "sourceDefinedCursor": true}
    ]}});
    let unknown = p.unknown_keys("AirbyteMessage", &catalog);
    assert_eq!(unknown[0].parent, "/catalog/streams/0");
    assert_eq!(unknown[0].definition.as_deref(), Some("AirbyteStream"));
}

#[test]
fn schema_errors_definitions_and_enums() {
    let p = protocol();
    let errors = p.validate("AirbyteMessage", &json!({}));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("\"type\" is a required property")),
        "{errors:?}"
    );
    assert_eq!(p.fields("Nope"), (Vec::new(), Vec::new()));
    assert!(p.enum_values("Nope").is_empty());
    assert!(p
        .enum_values("DestinationSyncMode")
        .contains(&"soft_delete".to_string()));
    assert_eq!(p.version(), "0.18.0");
}

#[test]
fn other_schemas_walk_the_same_way() {
    let p = Protocol::from_schema(json!({"definitions": {
        "Root": {"properties": {
            "map": {"type": "object", "additionalProperties": {"$ref": "#/definitions/Leaf"}},
            "list": {"type": "array"},
            "dangling": {"$ref": "#/definitions/Missing"}
        }},
        "Leaf": {"properties": {"ok": {}}}
    }}));
    let found = p.unknown_keys(
        "Root",
        &json!({
            "map": {"a": {"ok": 1, "bad": 2}},
            "list": [{"anything": 1}],
            "dangling": {"whatever": 1}
        }),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].parent.as_str(), found[0].key.as_str()),
        ("/map/a", "bad")
    );
    assert_eq!(p.version(), "unknown");
}

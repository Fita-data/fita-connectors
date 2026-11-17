//! `StreamStates`: reading the state file Airbyte passes to `read`.

use airbyte_protocol::StreamStates;
use serde_json::json;

#[test]
fn keeps_the_state_of_each_stream() {
    let states = StreamStates::from_value(json!([
        {"type": "STREAM", "stream": {"stream_descriptor": {"name": "users"}, "stream_state": {"offset": 4}}, "sourceStats": {"recordCount": 4.0}},
        {"type": "STREAM", "stream": {"stream_descriptor": {"name": "orders", "namespace": "shop"}, "stream_state": {"page": 2}}}
    ]))
    .unwrap();
    assert_eq!(states.get("users"), Some(&json!({"offset": 4})));
    assert_eq!(states.get("orders"), Some(&json!({"page": 2})));
    assert_eq!(states.get("notes"), None);
}

#[test]
fn ignores_entries_without_a_stream_state() {
    let states = StreamStates::from_value(json!([
        {"type": "STREAM", "stream": {"stream_descriptor": {"name": "users"}}},
        {"type": "GLOBAL", "global": {"shared_state": {"lsn": 9}, "stream_states": []}},
        {"type": "LEGACY", "data": {"users": {"offset": 1}}}
    ]))
    .unwrap();
    assert_eq!(states, StreamStates::default());
}

#[test]
fn the_legacy_object_and_an_empty_list_hold_no_state() {
    for value in [json!({"users": {"offset": 4}}), json!({}), json!([])] {
        assert_eq!(
            StreamStates::from_value(value.clone()).unwrap(),
            StreamStates::default(),
            "{value}"
        );
    }
}

#[test]
fn rejects_what_is_not_a_state() {
    for value in [
        json!("last_row"),
        json!(null),
        json!([{"type": "UNKNOWN"}]),
        json!([1]),
    ] {
        assert!(StreamStates::from_value(value.clone()).is_err(), "{value}");
    }
}

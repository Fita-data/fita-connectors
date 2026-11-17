//! Parsing connector stdout and picking messages out of it.

use airbyte_protocol::{AirbyteMessage, FailureType, LogLevel, MessageWriter, Status};
use airbyte_testkit::{parse_stdout, Output};
use serde_json::{json, Value};

fn lines(messages: &[AirbyteMessage]) -> String {
    let mut writer = MessageWriter::new(Vec::new());
    for message in messages {
        writer.write(message).unwrap();
    }
    String::from_utf8(writer.into_inner()).unwrap()
}

fn output(messages: Vec<AirbyteMessage>, success: bool) -> Output {
    Output {
        messages,
        success,
        stderr: "the stderr text".into(),
    }
}

#[test]
fn parses_every_line() {
    let messages = vec![
        AirbyteMessage::log(LogLevel::Info, "starting"),
        AirbyteMessage::record("users", json!({"id": 1})),
        AirbyteMessage::stream_state("users", json!({"offset": 1})),
    ];
    assert_eq!(parse_stdout(&lines(&messages)), messages);
    assert_eq!(parse_stdout(""), []);
}

#[test]
#[should_panic(expected = "stdout does not end with a newline")]
fn rejects_a_last_line_without_newline() {
    parse_stdout(lines(&[AirbyteMessage::connection_succeeded()]).trim_end());
}

#[test]
#[should_panic(expected = "not JSON: starting up")]
fn rejects_plain_text() {
    parse_stdout("starting up\n");
}

#[test]
#[should_panic(expected = "not an object: [1]")]
fn rejects_json_that_is_not_an_object() {
    parse_stdout("[1]\n");
}

#[test]
#[should_panic(expected = r#"not an Airbyte message: {"type":"SPECS"}"#)]
fn rejects_an_object_that_is_not_a_message() {
    parse_stdout("{\"type\":\"SPECS\"}\n");
}

#[test]
fn the_single_message_helpers_return_the_payload() {
    let spec = output(vec![AirbyteMessage::spec(json!({"type": "object"}))], true);
    assert_eq!(
        spec.spec().connection_specification,
        json!({"type": "object"})
    );

    let status = output(vec![AirbyteMessage::connection_failed("no file")], true);
    assert_eq!(status.connection_status().status, Status::Failed);
    assert_eq!(
        status.connection_status().message.as_deref(),
        Some("no file")
    );

    let catalog = output(vec![AirbyteMessage::catalog(Vec::new())], true);
    assert!(catalog.catalog().streams.is_empty());
}

#[test]
#[should_panic(expected = "expected exactly one SPEC message")]
fn spec_needs_exactly_one_message() {
    let spec = AirbyteMessage::spec(json!({}));
    output(vec![spec.clone(), spec], true).spec();
}

#[test]
#[should_panic(expected = "expected exactly one CONNECTION_STATUS message")]
fn connection_status_needs_that_message() {
    output(vec![AirbyteMessage::spec(json!({}))], true).connection_status();
}

#[test]
#[should_panic(expected = "expected exactly one CATALOG message")]
fn catalog_needs_that_message() {
    output(Vec::new(), true).catalog();
}

#[test]
fn records_and_states_of_one_stream_in_order() {
    let run = output(
        vec![
            AirbyteMessage::record("users", json!({"id": 1})),
            AirbyteMessage::record("orders", json!({"id": 9})),
            AirbyteMessage::stream_state("users", json!({"offset": 1})),
            AirbyteMessage::log(LogLevel::Info, "between"),
            AirbyteMessage::record("users", json!({"id": 2})),
            AirbyteMessage::stream_state("orders", json!({"offset": 9})),
            AirbyteMessage::stream_state("users", json!({"offset": 2})),
        ],
        true,
    );
    assert_eq!(run.records("users"), [json!({"id": 1}), json!({"id": 2})]);
    assert_eq!(run.records("orders"), [json!({"id": 9})]);
    assert_eq!(run.records("notes"), Vec::<Value>::new());
    assert_eq!(
        run.stream_states("users"),
        [json!({"offset": 1}), json!({"offset": 2})]
    );
    assert_eq!(run.stream_states("notes"), Vec::<Value>::new());
}

#[test]
fn a_state_without_stream_state_is_null_and_other_states_are_skipped() {
    let messages = parse_stdout(concat!(
        r#"{"type":"STATE","state":{"type":"STREAM","stream":{"stream_descriptor":{"name":"users"}}}}"#,
        "\n",
        r#"{"type":"STATE","state":{"type":"GLOBAL"}}"#,
        "\n",
    ));
    assert_eq!(output(messages, true).stream_states("users"), [Value::Null]);
}

#[test]
fn trace_error_is_the_error_of_the_last_message() {
    let run = output(
        vec![
            AirbyteMessage::record("users", json!({"id": 1})),
            AirbyteMessage::error(FailureType::ConfigError, "bad path"),
        ],
        false,
    );
    let error = run.trace_error();
    assert_eq!(error.failure_type, Some(FailureType::ConfigError));
    assert_eq!(error.message, "bad path");
}

#[test]
#[should_panic(expected = "expected a TRACE message last")]
fn trace_error_needs_a_trace_last() {
    output(
        vec![
            AirbyteMessage::error(FailureType::SystemError, "boom"),
            AirbyteMessage::log(LogLevel::Info, "after"),
        ],
        false,
    )
    .trace_error();
}

#[test]
#[should_panic(expected = "expected the last TRACE message to hold an error")]
fn trace_error_needs_an_error_in_the_trace() {
    let messages =
        parse_stdout("{\"type\":\"TRACE\",\"trace\":{\"type\":\"ERROR\",\"emitted_at\":1.0}}\n");
    output(messages, false).trace_error();
}

#[test]
fn assert_success_and_failure_return_the_output() {
    let ok = output(Vec::new(), true);
    assert_eq!(ok.assert_success(), &ok);
    let failed = output(Vec::new(), false);
    assert_eq!(failed.assert_failure(), &failed);
}

#[test]
#[should_panic(expected = "expected success, the connector failed")]
fn assert_success_panics_on_failure() {
    output(Vec::new(), false).assert_success();
}

#[test]
#[should_panic(expected = "expected a failure, the connector succeeded")]
fn assert_failure_panics_on_success() {
    output(Vec::new(), true).assert_failure();
}

#[test]
#[should_panic(expected = "stderr: the stderr text")]
fn failures_show_the_messages_and_stderr() {
    output(vec![AirbyteMessage::log(LogLevel::Info, "hi")], false).assert_success();
}

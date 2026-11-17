//! What a connector run wrote, parsed into messages, with helpers to pick them out.

use airbyte_protocol::{
    AirbyteCatalog, AirbyteMessage, ConnectionStatus, ConnectorSpecification, ErrorTrace,
};
use serde_json::Value;

/// One run of a connector. The helpers panic with the messages and stderr when the output does not
/// have the expected shape, so a failing test shows what the connector did.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub messages: Vec<AirbyteMessage>,
    /// Whether the connector exited with status 0.
    pub success: bool,
    pub stderr: String,
}

impl Output {
    /// Panics unless the connector exited with status 0.
    pub fn assert_success(&self) -> &Self {
        if !self.success {
            self.fail("expected success, the connector failed");
        }
        self
    }

    /// Panics unless the connector exited with a status other than 0.
    pub fn assert_failure(&self) -> &Self {
        if self.success {
            self.fail("expected a failure, the connector succeeded");
        }
        self
    }

    /// The output of `spec`: exactly one SPEC message.
    pub fn spec(&self) -> &ConnectorSpecification {
        match self.messages.as_slice() {
            [AirbyteMessage::Spec { spec }] => spec,
            _ => self.fail("expected exactly one SPEC message"),
        }
    }

    /// The output of `check`: exactly one CONNECTION_STATUS message.
    pub fn connection_status(&self) -> &ConnectionStatus {
        match self.messages.as_slice() {
            [AirbyteMessage::ConnectionStatus { connection_status }] => connection_status,
            _ => self.fail("expected exactly one CONNECTION_STATUS message"),
        }
    }

    /// The output of `discover`: exactly one CATALOG message.
    pub fn catalog(&self) -> &AirbyteCatalog {
        match self.messages.as_slice() {
            [AirbyteMessage::Catalog { catalog }] => catalog,
            _ => self.fail("expected exactly one CATALOG message"),
        }
    }

    /// The data of every RECORD of `stream`, in order.
    pub fn records(&self, stream: &str) -> Vec<Value> {
        self.messages
            .iter()
            .filter_map(|m| match m {
                AirbyteMessage::Record { record } if record.stream == stream => {
                    Some(record.data.clone())
                }
                _ => None,
            })
            .collect()
    }

    /// The `stream_state` of every STREAM state of `stream`, in order. A state without one is
    /// `null`.
    pub fn stream_states(&self, stream: &str) -> Vec<Value> {
        self.messages
            .iter()
            .filter_map(|m| match m {
                AirbyteMessage::State { state } => state.stream.as_ref(),
                _ => None,
            })
            .filter(|s| s.stream_descriptor.name == stream)
            .map(|s| s.stream_state.clone().unwrap_or(Value::Null))
            .collect()
    }

    /// The error of the TRACE message a failed command ends with.
    pub fn trace_error(&self) -> &ErrorTrace {
        match self.messages.last() {
            Some(AirbyteMessage::Trace { trace }) => match &trace.error {
                Some(error) => error,
                None => self.fail("expected the last TRACE message to hold an error"),
            },
            _ => self.fail("expected a TRACE message last"),
        }
    }

    fn fail(&self, what: &str) -> ! {
        panic!(
            "{what}\nmessages: {:?}\nstderr: {}",
            self.messages, self.stderr
        )
    }
}

/// Parses connector stdout. Panics, naming the line, unless every line is a JSON object that is a
/// valid Airbyte message and the output ends with a newline.
pub fn parse_stdout(stdout: &str) -> Vec<AirbyteMessage> {
    assert!(
        stdout.is_empty() || stdout.ends_with('\n'),
        "stdout does not end with a newline: {stdout:?}"
    );
    stdout
        .lines()
        .map(|line| {
            let value: Value =
                serde_json::from_str(line).unwrap_or_else(|e| panic!("not JSON: {line}: {e}"));
            assert!(value.is_object(), "not an object: {line}");
            serde_json::from_value(value)
                .unwrap_or_else(|e| panic!("not an Airbyte message: {line}: {e}"))
        })
        .collect()
}

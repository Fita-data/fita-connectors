//! The messages a connector writes, one per line, and the payload of each kind.
//!
//! [`AirbyteMessage`] is the envelope; each kind has its payload in its own module, named after the
//! protocol area: [`spec`], [`connection`], [`catalog`], [`record`], [`state`], [`log`] and
//! [`trace`]. The constructors on [`AirbyteMessage`] build the common cases.

pub mod catalog;
pub mod connection;
pub mod log;
pub mod record;
pub mod spec;
pub mod state;
pub mod trace;

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use catalog::{AirbyteCatalog, AirbyteStream};
use connection::{ConnectionStatus, Status};
use log::{LogLevel, LogMessage};
use record::RecordMessage;
use spec::ConnectorSpecification;
use state::{StateMessage, StateStats, StreamDescriptor};
use trace::{ErrorTrace, FailureType, StreamStatus, StreamStatusTrace, TraceMessage, TraceType};

/// A single line of connector output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AirbyteMessage {
    Spec {
        spec: ConnectorSpecification,
    },
    ConnectionStatus {
        #[serde(rename = "connectionStatus")]
        connection_status: ConnectionStatus,
    },
    Catalog {
        catalog: AirbyteCatalog,
    },
    Record {
        record: RecordMessage,
    },
    State {
        state: StateMessage,
    },
    Log {
        log: LogMessage,
    },
    Trace {
        trace: TraceMessage,
    },
}

impl AirbyteMessage {
    pub fn spec(connection_specification: Value) -> Self {
        Self::Spec {
            spec: ConnectorSpecification {
                connection_specification,
                documentation_url: None,
            },
        }
    }

    pub fn connection_succeeded() -> Self {
        Self::ConnectionStatus {
            connection_status: ConnectionStatus {
                status: Status::Succeeded,
                message: None,
            },
        }
    }

    pub fn connection_failed(message: impl Into<String>) -> Self {
        Self::ConnectionStatus {
            connection_status: ConnectionStatus {
                status: Status::Failed,
                message: Some(message.into()),
            },
        }
    }

    pub fn catalog(streams: Vec<AirbyteStream>) -> Self {
        Self::Catalog {
            catalog: AirbyteCatalog { streams },
        }
    }

    pub fn record(stream: impl Into<String>, data: Value) -> Self {
        Self::Record {
            record: RecordMessage {
                stream: stream.into(),
                data,
                emitted_at: now_millis(),
                namespace: None,
            },
        }
    }

    pub fn stream_state(stream: impl Into<String>, stream_state: Value) -> Self {
        Self::State {
            state: StateMessage::stream(stream, stream_state),
        }
    }

    /// A stream state that also says how many records of the stream were emitted since its
    /// previous state.
    pub fn stream_state_with_count(
        stream: impl Into<String>,
        stream_state: Value,
        record_count: u64,
    ) -> Self {
        let mut state = StateMessage::stream(stream, stream_state);
        state.source_stats = Some(StateStats {
            record_count: record_count as f64,
        });
        Self::State { state }
    }

    /// A STREAM_STATUS trace for `stream`.
    pub fn stream_status(stream: impl Into<String>, status: StreamStatus) -> Self {
        Self::Trace {
            trace: TraceMessage {
                trace_type: TraceType::StreamStatus,
                emitted_at: now_millis() as f64,
                error: None,
                stream_status: Some(StreamStatusTrace {
                    stream_descriptor: StreamDescriptor {
                        name: stream.into(),
                        namespace: None,
                    },
                    status,
                }),
            },
        }
    }

    pub fn log(level: LogLevel, message: impl Into<String>) -> Self {
        Self::Log {
            log: LogMessage {
                level,
                message: message.into(),
                stack_trace: None,
            },
        }
    }

    pub fn error(failure_type: FailureType, message: impl Into<String>) -> Self {
        Self::Trace {
            trace: TraceMessage {
                trace_type: TraceType::Error,
                emitted_at: now_millis() as f64,
                error: Some(ErrorTrace {
                    message: message.into(),
                    internal_message: None,
                    stack_trace: None,
                    failure_type: Some(failure_type),
                }),
                stream_status: None,
            },
        }
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

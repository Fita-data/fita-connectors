//! The Airbyte protocol for the connectors in this repository: message types, a writer that emits
//! one message per line, and a runner that turns a [`Source`] into a connector program.
//!
//! - [`message`]: every message kind and its payload, one module per protocol area.
//! - [`MessageWriter`]: writes messages as JSON lines.
//! - [`Source`]: what a connector implements, one method per command.
//! - [`run`]: the `main` of a connector: parses the command line and runs the command.
//!
//! Only the parts of the protocol that the connectors in this repository use are modelled.
//! Optional fields are skipped when empty so the output stays compact.

pub mod message;

mod error;
mod runner;
mod source;
mod stream_states;
mod writer;

pub use error::ConnectorError;
pub use message::catalog::{
    AirbyteCatalog, AirbyteStream, ConfiguredAirbyteCatalog, ConfiguredAirbyteStream,
    DestinationSyncMode, SyncMode,
};
pub use message::connection::{ConnectionStatus, Status};
pub use message::log::{LogLevel, LogMessage};
pub use message::record::RecordMessage;
pub use message::spec::ConnectorSpecification;
pub use message::state::{StateMessage, StateStats, StateType, StreamDescriptor, StreamState};
pub use message::trace::{
    ErrorTrace, FailureType, StreamStatus, StreamStatusTrace, TraceMessage, TraceType,
};
pub use message::AirbyteMessage;
pub use runner::{run, run_with};
pub use source::Source;
pub use stream_states::StreamStates;
pub use writer::MessageWriter;

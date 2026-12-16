//! What a source connector implements. The runner calls one method per command.

use std::io::Write;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{AirbyteStream, ConfiguredAirbyteCatalog, ConnectorError, MessageWriter, StreamStates};

/// A source connector, run with [`crate::run`]. The runner loads the files the platform passes,
/// so each method gets parsed input.
pub trait Source {
    /// The config the user fills in from the spec.
    type Config: DeserializeOwned;

    /// JSON Schema of the config, for the SPEC message.
    fn spec(&self) -> Value;

    /// Where the connector is documented, for the SPEC message. The platform links to it.
    fn documentation_url(&self) -> Option<String> {
        None
    }

    /// Rules on the config that its JSON Schema cannot state. Runs after the config is loaded,
    /// before `check`, `discover` and `read`.
    fn validate(&self, _config: &Self::Config) -> Result<(), ConnectorError> {
        Ok(())
    }

    /// Whether the source can be read with `config`. An error becomes a FAILED status with its
    /// message.
    fn check(&self, config: &Self::Config) -> Result<(), ConnectorError>;

    /// The streams the source offers.
    fn discover(&self, config: &Self::Config) -> Result<Vec<AirbyteStream>, ConnectorError>;

    /// Writes the records and states of the streams in `catalog`, resuming from `state`.
    fn read<W: Write>(
        &self,
        config: &Self::Config,
        catalog: &ConfiguredAirbyteCatalog,
        state: &StreamStates,
        out: &mut MessageWriter<W>,
    ) -> Result<(), ConnectorError>;
}

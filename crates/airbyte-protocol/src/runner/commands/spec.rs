//! `spec`: the JSON Schema of the config.

use std::io::Write;

use clap::Args;

use super::Command;
use crate::{AirbyteMessage, ConnectorError, MessageWriter, Source};

#[derive(Args)]
pub(crate) struct SpecCommand {}

impl<S: Source, W: Write> Command<S, W> for SpecCommand {
    fn execute(&self, source: &S, out: &mut MessageWriter<W>) -> Result<(), ConnectorError> {
        out.write(&AirbyteMessage::spec(source.spec()))?;
        Ok(())
    }
}

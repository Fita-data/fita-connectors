//! `spec`: the JSON Schema of the config.

use std::io::Write;

use clap::Args;

use super::Command;
use crate::{AirbyteMessage, ConnectorError, MessageWriter, Source};

#[derive(Args)]
pub(crate) struct SpecCommand {}

impl<S: Source, W: Write> Command<S, W> for SpecCommand {
    fn execute(&self, source: &S, out: &mut MessageWriter<W>) -> Result<(), ConnectorError> {
        let mut message = AirbyteMessage::spec(source.spec());
        if let AirbyteMessage::Spec { spec } = &mut message {
            spec.documentation_url = source.documentation_url();
        }
        out.write(&message)?;
        Ok(())
    }
}

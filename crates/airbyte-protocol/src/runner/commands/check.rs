//! `check`: whether the source can be read with the config. Every problem, including a config
//! that cannot be loaded, is reported as a FAILED status, so the command itself succeeds.

use std::io::Write;
use std::path::PathBuf;

use clap::Args;

use super::Command;
use crate::runner::input;
use crate::{AirbyteMessage, ConnectorError, MessageWriter, Source};

#[derive(Args)]
pub(crate) struct CheckCommand {
    #[arg(long)]
    config: PathBuf,
}

impl<S: Source, W: Write> Command<S, W> for CheckCommand {
    fn execute(&self, source: &S, out: &mut MessageWriter<W>) -> Result<(), ConnectorError> {
        let status = match input::config(source, &self.config).and_then(|c| source.check(&c)) {
            Ok(()) => AirbyteMessage::connection_succeeded(),
            Err(e) => AirbyteMessage::connection_failed(e.message),
        };
        out.write(&status)?;
        Ok(())
    }
}

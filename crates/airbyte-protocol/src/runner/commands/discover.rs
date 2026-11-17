//! `discover`: the streams of the source, in one CATALOG message.

use std::io::Write;
use std::path::PathBuf;

use clap::Args;

use super::Command;
use crate::runner::input;
use crate::{AirbyteMessage, ConnectorError, MessageWriter, Source};

#[derive(Args)]
pub(crate) struct DiscoverCommand {
    #[arg(long)]
    config: PathBuf,
}

impl<S: Source, W: Write> Command<S, W> for DiscoverCommand {
    fn execute(&self, source: &S, out: &mut MessageWriter<W>) -> Result<(), ConnectorError> {
        let config = input::config(source, &self.config)?;
        let streams = source.discover(&config)?;
        out.write(&AirbyteMessage::catalog(streams))?;
        Ok(())
    }
}

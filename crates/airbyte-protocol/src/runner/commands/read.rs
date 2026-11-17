//! `read`: the records of the configured streams, resuming from the state when one is given.
//! The config, catalog and state are loaded in that order, before the source reads anything.

use std::io::Write;
use std::path::PathBuf;

use clap::Args;

use super::Command;
use crate::runner::input;
use crate::{ConnectorError, MessageWriter, Source};

#[derive(Args)]
pub(crate) struct ReadCommand {
    #[arg(long)]
    config: PathBuf,
    #[arg(long)]
    catalog: PathBuf,
    #[arg(long)]
    state: Option<PathBuf>,
}

impl<S: Source, W: Write> Command<S, W> for ReadCommand {
    fn execute(&self, source: &S, out: &mut MessageWriter<W>) -> Result<(), ConnectorError> {
        let config = input::config(source, &self.config)?;
        let catalog = input::catalog(&self.catalog)?;
        let state = input::state(self.state.as_deref())?;
        source.read(&config, &catalog, &state, out)
    }
}

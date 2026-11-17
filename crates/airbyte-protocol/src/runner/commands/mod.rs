//! The protocol commands. Each one is a [`Command`] strategy with its own arguments and its own
//! way to report problems, and [`command_for`] is the factory that picks it for an invocation.
//!
//! | Command | Writes | On error |
//! | --- | --- | --- |
//! | [`SpecCommand`] | one SPEC | TRACE, exit 1 |
//! | [`CheckCommand`] | one CONNECTION_STATUS | FAILED status, exit 0 |
//! | [`DiscoverCommand`] | one CATALOG | TRACE, exit 1 |
//! | [`ReadCommand`] | what the source writes | TRACE, exit 1 |
//!
//! To add a command, implement [`Command`] in its own module, add a variant to
//! [`super::cli::Invocation`] and return the command from [`command_for`].

mod check;
mod discover;
mod read;
mod spec;

use std::io::Write;

pub(crate) use check::CheckCommand;
pub(crate) use discover::DiscoverCommand;
pub(crate) use read::ReadCommand;
pub(crate) use spec::SpecCommand;

use super::cli::Invocation;
use crate::{ConnectorError, MessageWriter, Source};

/// One protocol command. An error is turned into a TRACE message and a failing exit code.
pub(crate) trait Command<S: Source, W: Write> {
    fn execute(&self, source: &S, out: &mut MessageWriter<W>) -> Result<(), ConnectorError>;
}

/// The command for an invocation.
pub(crate) fn command_for<S: Source, W: Write>(invocation: Invocation) -> Box<dyn Command<S, W>> {
    match invocation {
        Invocation::Spec(command) => Box::new(command),
        Invocation::Check(command) => Box::new(command),
        Invocation::Discover(command) => Box::new(command),
        Invocation::Read(command) => Box::new(command),
    }
}

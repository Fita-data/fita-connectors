//! Runs a [`Source`] the way the Airbyte platform calls it.
//!
//! [`cli`] parses the command line into an [`cli::Invocation`], [`commands::command_for`] picks
//! the [`commands::Command`] strategy for it, and [`run_with`] turns its result into the exit
//! code. The config, catalog and state files are loaded by [`input`].

mod cli;
mod commands;
mod input;

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use crate::{AirbyteMessage, ConnectorError, MessageWriter, Source};

/// Runs `source` with the process arguments, writing messages to stdout. `name` and `version` are
/// the connector's, for `--version`: pass `env!("CARGO_PKG_NAME")` and `env!("CARGO_PKG_VERSION")`.
pub fn run<S: Source>(source: &S, name: &'static str, version: &'static str) -> ExitCode {
    run_with(
        source,
        name,
        version,
        std::env::args_os(),
        &mut MessageWriter::stdout(),
    )
}

/// [`run`] with the arguments, program name first, and the writer given.
///
/// Exits with failure when a command fails, after a TRACE error message, or when the output
/// cannot be written. `check` reports its failures as a FAILED status and succeeds. Invalid
/// arguments exit with 2 and a usage message on stderr.
pub fn run_with<S, W, I, T>(
    source: &S,
    name: &'static str,
    version: &'static str,
    args: I,
    out: &mut MessageWriter<W>,
) -> ExitCode
where
    S: Source,
    W: Write,
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let invocation = match cli::parse(name, version, args) {
        Ok(invocation) => invocation,
        Err(e) => {
            let _ = e.print();
            return ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(2));
        }
    };
    let result = commands::command_for(invocation).execute(source, out);
    finish(result, out)
}

/// A failed command ends with a TRACE error. The run fails if the command failed or if the
/// output could not be flushed.
fn finish<W: Write>(result: Result<(), ConnectorError>, out: &mut MessageWriter<W>) -> ExitCode {
    let failed = match result {
        Ok(()) => false,
        Err(e) => {
            let _ = out.write(&AirbyteMessage::error(e.failure_type, e.message));
            true
        }
    };
    if out.flush().is_err() || failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

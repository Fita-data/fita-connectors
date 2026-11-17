//! The command line of a connector: one subcommand per protocol command, with its arguments.

use std::ffi::OsString;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

use super::commands::{CheckCommand, DiscoverCommand, ReadCommand, SpecCommand};

// No doc comment here: clap would show it as the description of every connector.
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    invocation: Invocation,
}

// The command asked for, with its arguments. No doc comment, for the same reason as on `Cli`.
#[derive(Subcommand)]
pub(crate) enum Invocation {
    /// Print the config schema.
    Spec(SpecCommand),
    /// Check that the source can be read with the config.
    Check(CheckCommand),
    /// List the streams of the source.
    Discover(DiscoverCommand),
    /// Emit the records of the configured streams.
    Read(ReadCommand),
}

/// Parses `args`, program name first. `name` and `version` are the connector's, for `--version`
/// and the usage text.
pub(crate) fn parse<I, T>(
    name: &'static str,
    version: &'static str,
    args: I,
) -> Result<Invocation, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let matches = Cli::command()
        .name(name)
        .version(version)
        .try_get_matches_from(args)?;
    Ok(Cli::from_arg_matches(&matches)?.invocation)
}

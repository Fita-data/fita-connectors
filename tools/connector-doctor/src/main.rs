//! connector-doctor: see the crate documentation and README.md.

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    connector_doctor::cli::main(connector_doctor::cli::Cli::parse())
}

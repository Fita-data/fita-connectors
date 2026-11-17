//! The command line: arguments, and one handler per command in [`commands`].

mod commands;
mod git;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use crate::prompt::InputMode;
use crate::rules::Layer;
use crate::scenario::Format;
use crate::Options;

#[derive(Parser)]
#[command(
    version,
    about = "Finds Airbyte compatibility problems in a connector, fixes the simple ones and asks for help with the rest"
)]
pub struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Check a connector and report every problem.
    Check(Target),
    /// Fix what can be fixed. Shows the diffs unless --apply is given.
    Fix {
        #[command(flatten)]
        target: Target,
        /// Write the fixes. Each one is verified and reverted if it does not work.
        #[arg(long)]
        apply: bool,
        /// Allow --apply on a git tree with uncommitted changes.
        #[arg(long)]
        allow_dirty: bool,
        /// When to ask for decisions.
        #[arg(long, value_enum, default_value = "auto")]
        input: InputMode,
    },
    /// List every rule.
    ListRules,
    /// Explain one rule.
    Explain { rule: String },
}

#[derive(Args)]
struct Target {
    /// Connector directory, for example connectors/source-excel-multisheet.
    connector: PathBuf,
    /// Scenario file to use instead of the one in the connector directory.
    #[arg(long)]
    scenario: Option<PathBuf>,
    /// Scenario format to pick when both files exist.
    #[arg(long, value_enum)]
    format: Option<FormatArg>,
    /// Only run these layers (comma separated).
    #[arg(long, value_enum, value_delimiter = ',')]
    layer: Vec<Layer>,
    /// Only report these rules (comma separated ids, like W003,R009).
    #[arg(long, value_delimiter = ',')]
    rule: Vec<String>,
    /// Show diffs and the fix for every finding.
    #[arg(long, short)]
    verbose: bool,
    /// Directory for the report and work files. Defaults to target/doctor/<connector>.
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum FormatArg {
    Doctor,
    Acceptance,
}

impl Target {
    fn options(&self) -> Options {
        Options {
            connector: self.connector.clone(),
            scenario: self.scenario.clone(),
            format: self.format.map(|f| match f {
                FormatArg::Doctor => Format::Doctor,
                FormatArg::Acceptance => Format::Acceptance,
            }),
            layers: self.layer.clone(),
            rules: self.rule.clone(),
            work_dir: self.out.as_ref().map(|o| o.join("work")),
        }
    }
}

/// Runs a command. Exit code 0 without errors, 1 with errors left, 2 when the doctor fails.
pub fn main(cli: Cli) -> ExitCode {
    let result = match cli.command {
        Cmd::ListRules => commands::list_rules(),
        Cmd::Explain { rule } => commands::explain(&rule),
        Cmd::Check(target) => commands::check(&target),
        Cmd::Fix {
            target,
            apply,
            allow_dirty,
            input,
        } => commands::fix(&target, apply, allow_dirty, input),
    };
    result.unwrap_or_else(|e| {
        eprintln!("connector-doctor: {e}");
        ExitCode::from(2)
    })
}

/// Prints to stdout, ignoring a closed pipe (for example `| head`).
fn out(text: &str) {
    let _ = std::io::stdout().write_all(text.as_bytes());
}

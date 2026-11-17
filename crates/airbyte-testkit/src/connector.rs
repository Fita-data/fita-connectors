//! Runs a connector program and collects its output.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::output::{parse_stdout, Output};

/// A connector program. Every run panics if the program cannot start or if a stdout line is not
/// a valid Airbyte message.
#[derive(Debug, Clone)]
pub struct Connector {
    program: PathBuf,
    leading_args: Vec<OsString>,
}

impl Connector {
    /// The connector binary, usually `env!("CARGO_BIN_EXE_<name>")` in the connector's tests.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            leading_args: Vec::new(),
        }
    }

    /// Arguments that go before the command on every run, for a connector started through
    /// another program, like `docker run --rm -i <image>`.
    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.leading_args
            .extend(args.into_iter().map(|a| a.as_ref().to_owned()));
        self
    }

    pub fn spec(&self) -> Output {
        self.run(["spec"])
    }

    pub fn check(&self, config: &Path) -> Output {
        self.run([OsStr::new("check"), "--config".as_ref(), config.as_ref()])
    }

    pub fn discover(&self, config: &Path) -> Output {
        self.run([OsStr::new("discover"), "--config".as_ref(), config.as_ref()])
    }

    pub fn read(&self, config: &Path, catalog: &Path, state: Option<&Path>) -> Output {
        self.run(read_args(config, catalog, state))
    }

    /// Runs the connector with any arguments, for cases the other methods do not cover.
    pub fn run<I, S>(&self, args: I) -> Output
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let output = self
            .command(args)
            .output()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", self.program.display()));
        let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
        Output {
            messages: parse_stdout(&stdout),
            success: output.status.success(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    /// Starts `read` with stdout already closed, as when the platform stops reading, and returns
    /// whether the connector exited with success. A connector must fail, or data is lost silently.
    pub fn read_with_closed_stdout(&self, config: &Path, catalog: &Path) -> bool {
        let mut child = self
            .command(read_args(config, catalog, None))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", self.program.display()));
        drop(child.stdout.take());
        child.wait().expect("wait for the connector").success()
    }

    fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = Command::new(&self.program);
        command.args(&self.leading_args).args(args);
        command
    }
}

fn read_args<'a>(config: &'a Path, catalog: &'a Path, state: Option<&'a Path>) -> Vec<&'a OsStr> {
    let mut args = vec![
        OsStr::new("read"),
        "--config".as_ref(),
        config.as_ref(),
        "--catalog".as_ref(),
        catalog.as_ref(),
    ];
    if let Some(state) = state {
        args.extend([OsStr::new("--state"), state.as_ref()]);
    }
    args
}

//! Writing a scenario's fixtures before the connector runs.

use std::path::Path;
use std::process::Command;

use super::cargo::{run_example, tail};
use crate::project::Project;
use crate::scenario::{Setup, DEFAULT_FIXTURE_EXAMPLE};

/// Runs the scenario's setup, or the connector's `doctor_fixtures` example when the scenario
/// declares none, with `dir` as the fixture directory.
pub fn prepare(project: &Project, setup: Option<&Setup>, dir: &Path) -> Result<(), String> {
    let default = default_example(project);
    match setup.or(default.as_ref()) {
        None => Ok(()),
        Some(Setup::Example(name)) => {
            run_example(project, name, &[dir.to_string_lossy().into_owned()])
        }
        Some(Setup::Command(args)) => run_command(project, args),
    }
}

fn default_example(project: &Project) -> Option<Setup> {
    let file = project
        .dir
        .join("examples")
        .join(format!("{DEFAULT_FIXTURE_EXAMPLE}.rs"));
    file.is_file()
        .then(|| Setup::Example(DEFAULT_FIXTURE_EXAMPLE.into()))
}

/// Runs a setup command from the connector directory.
fn run_command(project: &Project, args: &[String]) -> Result<(), String> {
    let (program, rest) = args.split_first().ok_or("setup command is empty")?;
    let out = Command::new(program)
        .args(rest)
        .current_dir(&project.dir)
        .output()
        .map_err(|e| format!("Cannot run setup command {program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!(
        "Setup command failed: {}",
        tail(&String::from_utf8_lossy(&out.stderr), 20)
    ))
}

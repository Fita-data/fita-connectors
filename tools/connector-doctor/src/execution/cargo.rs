//! Building the connector and running its examples with cargo.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

use crate::project::Project;

/// The cargo binary: the one running the doctor when there is one, else `cargo` on the PATH.
pub fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

/// The last `lines` lines of a text, for error messages.
pub fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// Builds the connector binary and returns its path.
pub fn build(project: &Project) -> Result<PathBuf, String> {
    let output = Command::new(cargo())
        .current_dir(&project.workspace_root)
        .args([
            "build",
            "--quiet",
            "-p",
            &project.package,
            "--bin",
            &project.binary,
        ])
        .arg("--message-format=json-render-diagnostics")
        .output()
        .map_err(|e| format!("Cannot run cargo: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo build -p {} failed:\n{}",
            project.package,
            tail(&String::from_utf8_lossy(&output.stderr), 40)
        ));
    }
    let missing = format!(
        "cargo built {} but reported no executable named {}",
        project.package, project.binary
    );
    executable(&String::from_utf8_lossy(&output.stdout), &project.binary).ok_or(missing)
}

/// The path of the binary `name` in cargo's `--message-format=json` output.
pub fn executable(cargo_json: &str, name: &str) -> Option<PathBuf> {
    cargo_json
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == name)
        .find_map(|m| m["executable"].as_str().map(PathBuf::from))
}

/// Runs `cargo run -p <package> --example <name> -- <args>`, used to generate fixtures.
pub fn run_example(project: &Project, example: &str, args: &[String]) -> Result<(), String> {
    let output = Command::new(cargo())
        .current_dir(&project.workspace_root)
        .args([
            "run",
            "--quiet",
            "-p",
            &project.package,
            "--example",
            example,
            "--",
        ])
        .args(args)
        .output()
        .map_err(|e| format!("Cannot run cargo: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "Fixture example {example} failed:\n{}",
        tail(&String::from_utf8_lossy(&output.stderr), 30)
    ))
}

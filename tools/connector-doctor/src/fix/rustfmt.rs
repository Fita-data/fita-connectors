//! Formatting Rust source with rustfmt through stdin, so only the given text is formatted.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::execution::cargo::tail;

/// Formats until the text stops changing: rustfmt is not always stable after one pass.
pub fn format_rust(text: &str) -> Result<String, String> {
    let mut current = rustfmt_once(text)?;
    for _ in 0..2 {
        let next = rustfmt_once(&current)?;
        if next == current {
            break;
        }
        current = next;
    }
    Ok(current)
}

fn rustfmt_once(text: &str) -> Result<String, String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2021", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run rustfmt: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("rustfmt has no stdin")?
        .write_all(text.as_bytes())
        .map_err(|e| format!("Cannot write to rustfmt: {e}"))?;
    let out = child
        .wait_with_output()
        .map_err(|e| format!("rustfmt failed: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "the change is not valid Rust: {}",
            tail(&String::from_utf8_lossy(&out.stderr), 10)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

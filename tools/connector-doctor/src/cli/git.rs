//! Fixes are only applied on a clean git tree, so they can be reviewed and undone with git.

use std::path::Path;
use std::process::Command;

pub fn ensure_clean(root: &Path) -> Result<(), String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["status", "--porcelain"])
        .output()
        .map_err(|e| format!("Cannot run git: {e}. Use --allow-dirty outside a git repository."))?;
    if !out.status.success() {
        return Err("Not a git repository. Use --allow-dirty to apply fixes anyway.".into());
    }
    if !out.stdout.is_empty() {
        return Err("The git tree has uncommitted changes. Commit or stash them, or use --allow-dirty, so fixes can be reviewed and undone with git.".into());
    }
    Ok(())
}

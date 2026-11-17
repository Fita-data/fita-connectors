//! Decides whether an applied fix worked: the touched packages still pass their tests, the
//! finding is gone, and no new error of the same rule appeared.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::execution::cargo::{cargo, tail};
use crate::finding::{Finding, Severity};
use crate::project::Project;

/// Checks the connector again from scratch: its findings and the spec it emits.
pub type Recheck<'a> = &'a dyn Fn() -> Result<(Vec<Finding>, Option<Value>), String>;

pub struct Verifier<'a> {
    pub project: &'a Project,
    pub recheck: Recheck<'a>,
}

impl Verifier<'_> {
    /// The findings and spec after the fix, or why the fix does not count as working.
    pub fn verify(
        &self,
        target: &Finding,
        before: &[Finding],
        touched: &[&Path],
    ) -> Result<(Vec<Finding>, Option<Value>), String> {
        for package in self.packages_to_test(touched) {
            self.cargo_test(&package)?;
        }
        let (after, spec) = (self.recheck)()?;
        if after
            .iter()
            .any(|f| f.fingerprint() == target.fingerprint())
        {
            return Err("the doctor still reports the problem after the change".into());
        }
        let known: BTreeSet<String> = before.iter().map(Finding::fingerprint).collect();
        if let Some(f) = after.iter().find(|f| {
            f.rule == target.rule
                && f.severity == Severity::Error
                && !known.contains(&f.fingerprint())
        }) {
            return Err(format!(
                "the change caused a new problem of the same kind: {}",
                f.title
            ));
        }
        Ok((after, spec))
    }

    /// Packages with a touched Rust file or manifest, plus the connector when there are any.
    fn packages_to_test(&self, touched: &[&Path]) -> BTreeSet<String> {
        let mut packages: BTreeSet<String> = touched
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "rs") || p.ends_with("Cargo.toml"))
            .filter_map(|p| Project::package_of(p))
            .collect();
        if !packages.is_empty() {
            packages.insert(self.project.package.clone());
        }
        packages
    }

    fn cargo_test(&self, package: &str) -> Result<(), String> {
        let out = Command::new(cargo())
            .current_dir(&self.project.workspace_root)
            .args(["test", "--quiet", "-p", package])
            .output()
            .map_err(|e| format!("Cannot run cargo: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        Err(format!(
            "`cargo test -p {package}` failed after the change:\n{}",
            tail(&text, 25)
        ))
    }
}

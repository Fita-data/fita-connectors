//! The result of a check or fix run, and how it is shown.
//!
//! Each output is a [`Renderer`]: [`TerminalRenderer`] for the console, [`MarkdownRenderer`]
//! and [`JsonRenderer`] for `report.md` and `report.json`.

mod json;
mod markdown;
mod terminal;

use std::path::{Path, PathBuf};

use serde::Serialize;

pub use json::JsonRenderer;
pub use markdown::MarkdownRenderer;
pub use terminal::TerminalRenderer;

use crate::finding::{Finding, FixClass, Severity};
use crate::fix::FixOutcome;

pub trait Renderer {
    fn render(&self, report: &Report) -> String;
}

#[derive(Serialize)]
pub struct Report {
    pub connector: String,
    pub protocol_version: String,
    pub scenario: Option<String>,
    pub findings: Vec<Finding>,
    pub fixes: Vec<FixOutcome>,
}

impl Report {
    pub fn problems(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|f| f.is_problem())
    }

    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }

    pub fn has_errors(&self) -> bool {
        self.count(Severity::Error) > 0
    }

    /// Problems of one fix class, errors first, then by rule.
    pub fn group(&self, class: FixClass) -> Vec<&Finding> {
        let mut g: Vec<&Finding> = self.problems().filter(|f| f.fix_class == class).collect();
        g.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.rule.cmp(b.rule)));
        g
    }

    pub fn skipped(&self) -> Vec<&Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Skipped)
            .collect()
    }

    /// `N errors, N warnings, N checks skipped`.
    pub fn totals(&self) -> String {
        format!(
            "{} errors, {} warnings, {} checks skipped",
            self.count(Severity::Error),
            self.count(Severity::Warning),
            self.count(Severity::Skipped)
        )
    }

    /// Writes report.md and report.json to `dir`.
    pub fn write(&self, dir: &Path) -> Result<(PathBuf, PathBuf), String> {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
        let md = dir.join("report.md");
        let json = dir.join("report.json");
        std::fs::write(&md, MarkdownRenderer.render(self)).map_err(|e| e.to_string())?;
        std::fs::write(&json, JsonRenderer.render(self)).map_err(|e| e.to_string())?;
        Ok((md, json))
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text)
}

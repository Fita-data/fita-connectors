//! What a rule reports: the problem, the evidence, and how it can be fixed.

use std::fmt;
use std::path::PathBuf;

use serde::Serialize;

use crate::fix::plan::{Decision, FixPlan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Breaks the connector in Airbyte.
    Error,
    /// Works today but is fragile, or misses something Airbyte uses.
    Warning,
    /// A check that could not run, for example because the scenario has no valid config.
    Skipped,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Skipped => "skipped",
        })
    }
}

/// How a finding gets fixed. Every rule declares this up front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FixClass {
    /// The doctor applies the fix on `fix --apply` and verifies it.
    Auto,
    /// The fix is mechanical but a person picks the option or writes the text.
    Decision,
    /// A person has to change the connector. The doctor explains what and where.
    Manual,
}

impl fmt::Display for FixClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FixClass::Auto => "auto",
            FixClass::Decision => "decision",
            FixClass::Manual => "manual",
        })
    }
}

/// A place in the connector source, when the rule can tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    pub file: PathBuf,
    /// 1-based line, when known.
    pub line: Option<usize>,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}", self.file.display()),
            None => write!(f, "{}", self.file.display()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    /// Rule id, for example `W003`.
    pub rule: &'static str,
    /// Identifies this finding within the rule, so the same problem is recognised across runs.
    pub key: String,
    pub severity: Severity,
    /// One line saying what is wrong.
    pub title: String,
    /// Why it matters for Airbyte.
    pub why: String,
    /// Offending output lines, JSON pointers, error messages.
    pub evidence: Vec<String>,
    pub location: Option<Location>,
    pub fix_class: FixClass,
    /// What a person should do, for decision and manual findings, or what the auto fix does.
    pub how_to_fix: String,
    /// The machine fix, for auto findings.
    #[serde(skip)]
    pub plan: Option<FixPlan>,
    /// The question to ask, for decision findings.
    #[serde(skip)]
    pub decision: Option<Decision>,
}

impl Finding {
    pub fn new(rule: &'static str, severity: Severity, title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            rule,
            key: title.clone(),
            severity,
            title,
            why: String::new(),
            evidence: Vec::new(),
            location: None,
            fix_class: FixClass::Manual,
            how_to_fix: String::new(),
            plan: None,
            decision: None,
        }
    }

    pub fn error(rule: &'static str, title: impl Into<String>) -> Self {
        Self::new(rule, Severity::Error, title)
    }

    pub fn warning(rule: &'static str, title: impl Into<String>) -> Self {
        Self::new(rule, Severity::Warning, title)
    }

    pub fn skipped(rule: &'static str, title: impl Into<String>) -> Self {
        Self::new(rule, Severity::Skipped, title)
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    pub fn evidence(mut self, line: impl Into<String>) -> Self {
        self.evidence.push(truncate(&line.into(), 600));
        self
    }

    pub fn location(mut self, location: Option<Location>) -> Self {
        self.location = location;
        self
    }

    pub fn manual(mut self, how_to_fix: impl Into<String>) -> Self {
        self.fix_class = FixClass::Manual;
        self.how_to_fix = how_to_fix.into();
        self
    }

    pub fn auto(mut self, plan: FixPlan) -> Self {
        self.fix_class = FixClass::Auto;
        self.how_to_fix = plan.describe();
        self.plan = Some(plan);
        self
    }

    pub fn decide(mut self, decision: Decision) -> Self {
        self.fix_class = FixClass::Decision;
        self.how_to_fix = decision.question.clone();
        self.decision = Some(decision);
        self
    }

    /// Stable identity across runs, used to tell whether a fix removed the finding.
    pub fn fingerprint(&self) -> String {
        format!("{}:{}", self.rule, self.key)
    }

    pub fn is_problem(&self) -> bool {
        self.severity != Severity::Skipped
    }
}

pub fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    format!("{cut}…")
}

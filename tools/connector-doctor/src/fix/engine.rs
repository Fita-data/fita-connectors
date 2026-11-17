//! The fix loop: take the next finding that has a fix, get its plan (asking a person for
//! decisions), preview or apply it, verify, and roll back what does not work.

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;
use serde_json::Value;

use super::fixer::{preview, FixContext};
use super::plan::FixPlan;
use super::transaction::Transaction;
use super::verify::{Recheck, Verifier};
use crate::finding::{Finding, FixClass};
use crate::project::Project;
use crate::prompt::Prompter;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status", content = "reason")]
pub enum FixStatus {
    /// Applied and verified.
    Fixed,
    /// Dry run: the diff was shown, nothing was written.
    Planned,
    /// Applied, failed verification, and rolled back.
    Reverted(String),
    /// Could not be applied.
    Failed(String),
    /// A decision that nobody answered.
    Skipped,
}

#[derive(Debug, Clone, Serialize)]
pub struct FixOutcome {
    pub rule: &'static str,
    pub fingerprint: String,
    pub title: String,
    pub status: FixStatus,
    pub diff: String,
}

impl FixOutcome {
    fn of(f: &Finding, status: FixStatus, diff: String) -> Self {
        Self {
            rule: f.rule,
            fingerprint: f.fingerprint(),
            title: f.title.clone(),
            status,
            diff,
        }
    }
}

pub struct FixRun {
    pub outcomes: Vec<FixOutcome>,
    /// Findings after the last fix.
    pub findings: Vec<Finding>,
}

struct Engine<'a> {
    project: &'a Project,
    apply: bool,
    recheck: Recheck<'a>,
    findings: Vec<Finding>,
    spec: Option<Value>,
    outcomes: Vec<FixOutcome>,
    tried: BTreeSet<String>,
    /// Fixes that did not work, by fingerprint, with the reason.
    escalated: HashMap<String, String>,
}

/// Runs fixes until none is left to try. Dry run unless `apply`.
pub fn run_fixes(
    project: &Project,
    apply: bool,
    prompter: &mut Prompter,
    recheck: Recheck,
) -> Result<FixRun, String> {
    let (findings, spec) = recheck()?;
    let mut engine = Engine {
        project,
        apply,
        recheck,
        findings,
        spec,
        outcomes: Vec::new(),
        tried: BTreeSet::new(),
        escalated: HashMap::new(),
    };
    while let Some(finding) = engine.next_finding() {
        engine.tried.insert(finding.fingerprint());
        match engine.plan_for(&finding, prompter) {
            None => engine.record(&finding, FixStatus::Skipped, String::new()),
            Some(plan) if apply => engine.apply(&finding, &plan),
            Some(plan) => engine.preview(&finding, &plan),
        }
    }
    Ok(engine.finish())
}

impl Engine<'_> {
    fn ctx(&self) -> FixContext<'_> {
        FixContext {
            project: self.project,
            spec: self.spec.as_ref(),
        }
    }

    /// The first finding not tried yet that has an automatic fix or a decision.
    fn next_finding(&self) -> Option<Finding> {
        self.findings
            .iter()
            .filter(|f| f.is_problem() && !self.tried.contains(&f.fingerprint()))
            .find(|f| match f.fix_class {
                FixClass::Auto => f.plan.is_some(),
                FixClass::Decision => f.decision.is_some(),
                FixClass::Manual => false,
            })
            .cloned()
    }

    /// The automatic plan, or the one a person chose. Decisions are only asked when applying.
    fn plan_for(&self, finding: &Finding, prompter: &mut Prompter) -> Option<FixPlan> {
        match finding.fix_class {
            FixClass::Auto => finding.plan.clone(),
            _ if !self.apply => None,
            _ => finding
                .decision
                .as_ref()
                .and_then(|d| prompter.ask(finding, d)),
        }
    }

    fn record(&mut self, finding: &Finding, status: FixStatus, diff: String) {
        self.outcomes.push(FixOutcome::of(finding, status, diff));
    }

    fn preview(&mut self, finding: &Finding, plan: &FixPlan) {
        match preview(plan, &self.ctx()) {
            Ok(diff) => self.record(finding, FixStatus::Planned, diff),
            Err(e) => self.record(finding, FixStatus::Failed(e), String::new()),
        }
    }

    fn apply(&mut self, finding: &Finding, plan: &FixPlan) {
        let mut tx = Transaction::new();
        if let Err(e) = tx.apply(plan, &self.ctx()) {
            tx.rollback();
            self.escalated.insert(finding.fingerprint(), e.clone());
            self.record(finding, FixStatus::Failed(e), String::new());
            return;
        }
        let diff = tx.diff(self.project);
        let verifier = Verifier {
            project: self.project,
            recheck: self.recheck,
        };
        match verifier.verify(finding, &self.findings, &tx.touched()) {
            Ok((findings, spec)) => {
                self.findings = findings;
                self.spec = spec;
                self.record(finding, FixStatus::Fixed, diff);
            }
            Err(reason) => {
                tx.rollback();
                self.escalated.insert(finding.fingerprint(), reason.clone());
                self.record(finding, FixStatus::Reverted(reason), diff);
            }
        }
    }

    /// Findings whose fix did not work go to a person, with the reason.
    fn finish(mut self) -> FixRun {
        for f in &mut self.findings {
            if let Some(reason) = self.escalated.get(&f.fingerprint()) {
                f.fix_class = FixClass::Manual;
                f.how_to_fix = format!(
                    "The automatic fix did not work: {reason}. What it tried: {}",
                    f.how_to_fix
                );
                f.plan = None;
            }
        }
        FixRun {
            outcomes: self.outcomes,
            findings: self.findings,
        }
    }
}

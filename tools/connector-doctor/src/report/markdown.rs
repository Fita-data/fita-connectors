use std::fmt::Write as _;

use super::{Renderer, Report};
use crate::finding::{Finding, FixClass};
use crate::fix::FixOutcome;

/// report.md: every finding with where, why, what to do and the evidence, manual ones first.
pub struct MarkdownRenderer;

const GROUPS: [(FixClass, &str); 3] = [
    (FixClass::Manual, "Needs a person"),
    (FixClass::Decision, "Needs a decision"),
    (FixClass::Auto, "Fixable automatically"),
];

impl Renderer for MarkdownRenderer {
    fn render(&self, report: &Report) -> String {
        let mut s = format!(
            "# connector-doctor report: {}\n\nAirbyte protocol {}. Scenario: {}.\n\n{}.\n\n",
            report.connector,
            report.protocol_version,
            report.scenario.as_deref().unwrap_or("none"),
            report.totals()
        );
        fixes(&mut s, &report.fixes);
        for (class, heading) in GROUPS {
            group(&mut s, heading, &report.group(class));
        }
        let skipped = report.skipped();
        if !skipped.is_empty() {
            let _ = writeln!(s, "## Skipped\n");
            for f in skipped {
                let _ = writeln!(s, "- {} {}", f.rule, f.title);
            }
        }
        s
    }
}

fn fixes(s: &mut String, fixes: &[FixOutcome]) {
    if fixes.is_empty() {
        return;
    }
    let _ = writeln!(s, "## Fixes\n");
    for f in fixes {
        let _ = writeln!(s, "### {} {}\n\nStatus: {:?}\n", f.rule, f.title, f.status);
        if !f.diff.is_empty() {
            let _ = writeln!(s, "```diff\n{}\n```\n", f.diff.trim_end());
        }
    }
}

fn group(s: &mut String, heading: &str, findings: &[&Finding]) {
    if findings.is_empty() {
        return;
    }
    let _ = writeln!(s, "## {heading}\n");
    for f in findings {
        finding(s, f);
    }
}

fn finding(s: &mut String, f: &Finding) {
    let _ = writeln!(s, "### {} ({}) {}\n", f.rule, f.severity, f.title);
    if let Some(loc) = &f.location {
        let _ = writeln!(s, "Where: `{loc}`\n");
    }
    if !f.why.is_empty() {
        let _ = writeln!(s, "Why it matters: {}\n", f.why);
    }
    let _ = writeln!(s, "What to do: {}\n", f.how_to_fix);
    if !f.evidence.is_empty() {
        let _ = writeln!(s, "Evidence:\n");
        for e in &f.evidence {
            let _ = writeln!(s, "```\n{e}\n```");
        }
        let _ = writeln!(s);
    }
}

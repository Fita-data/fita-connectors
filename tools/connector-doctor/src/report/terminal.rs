use std::fmt::Write as _;

use super::{first_line, Renderer, Report};
use crate::finding::{truncate, Finding, FixClass};
use crate::fix::{FixOutcome, FixStatus};

/// The console summary: what was fixed, then problems grouped by who fixes them. Details of
/// automatic and decision findings only with `verbose`.
pub struct TerminalRenderer {
    pub verbose: bool,
}

const GROUPS: [(FixClass, &str); 3] = [
    (FixClass::Auto, "Fixable automatically (run `fix --apply`)"),
    (
        FixClass::Decision,
        "Needs your decision (run `fix --apply` in a terminal)",
    ),
    (FixClass::Manual, "Needs a person"),
];

impl Renderer for TerminalRenderer {
    fn render(&self, report: &Report) -> String {
        let mut s = format!(
            "connector-doctor: {} (Airbyte protocol {}, scenario {})\n{}\n\n",
            report.connector,
            report.protocol_version,
            report.scenario.as_deref().unwrap_or("none"),
            report.totals()
        );
        self.fixes(&mut s, &report.fixes);
        for (class, heading) in GROUPS {
            self.group(&mut s, class, heading, &report.group(class));
        }
        skipped(&mut s, &report.skipped());
        s
    }
}

impl TerminalRenderer {
    fn fixes(&self, s: &mut String, fixes: &[FixOutcome]) {
        if fixes.is_empty() {
            return;
        }
        let _ = writeln!(s, "Fixes:");
        for f in fixes {
            let _ = writeln!(s, "  {}  {}  [{}]", f.rule, f.title, status(&f.status));
            if self.verbose && !f.diff.is_empty() {
                let _ = writeln!(s, "{}", indent(&f.diff, 6));
            }
        }
        let _ = writeln!(s);
    }

    fn group(&self, s: &mut String, class: FixClass, heading: &str, findings: &[&Finding]) {
        if findings.is_empty() {
            return;
        }
        let _ = writeln!(s, "{heading}:");
        for f in findings {
            let _ = writeln!(s, "  {} {:<7} {}", f.rule, f.severity.to_string(), f.title);
            if let Some(loc) = &f.location {
                let _ = writeln!(s, "        at {loc}");
            }
            if class == FixClass::Manual || self.verbose {
                let _ = writeln!(s, "        do: {}", first_line(&f.how_to_fix));
                if let Some(e) = f.evidence.first() {
                    let _ = writeln!(s, "        seen: {}", truncate(e, 200));
                }
            }
        }
        let _ = writeln!(s);
    }
}

fn skipped(s: &mut String, findings: &[&Finding]) {
    if findings.is_empty() {
        return;
    }
    let _ = writeln!(s, "Skipped:");
    for f in findings {
        let _ = writeln!(s, "  {} {}", f.rule, f.title);
    }
    let _ = writeln!(s);
}

fn status(status: &FixStatus) -> String {
    match status {
        FixStatus::Fixed => "fixed".into(),
        FixStatus::Planned => "would fix".into(),
        FixStatus::Reverted(r) => format!("reverted: {}", first_line(r)),
        FixStatus::Failed(r) => format!("failed: {}", first_line(r)),
        FixStatus::Skipped => "skipped".into(),
    }
}

fn indent(text: &str, n: usize) -> String {
    let pad = " ".repeat(n);
    text.lines()
        .map(|l| format!("{pad}{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

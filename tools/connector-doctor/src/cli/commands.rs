//! One function per command.

use std::process::ExitCode;

use super::{git, out, Target};
use crate::fix::run_fixes;
use crate::project::Project;
use crate::prompt::{InputMode, Prompter};
use crate::protocol::protocol;
use crate::report::{Renderer, Report, TerminalRenderer};
use crate::rules::{catalogue, doc};
use crate::{check as run_check, scenario};

pub fn list_rules() -> Result<ExitCode, String> {
    for r in catalogue() {
        out(&format!(
            "{}  {:<10} {:<8} {}\n",
            r.id,
            r.layer.to_string(),
            r.fix.to_string(),
            r.title
        ));
    }
    Ok(ExitCode::SUCCESS)
}

pub fn explain(rule: &str) -> Result<ExitCode, String> {
    let r = doc(rule).ok_or_else(|| format!("No rule {rule}. See list-rules."))?;
    out(&format!(
        "{} {}\n\nLayer: {}\nUsual fix: {}\n\n{}\n",
        r.id, r.title, r.layer, r.fix, r.why
    ));
    Ok(ExitCode::SUCCESS)
}

pub fn check(target: &Target) -> Result<ExitCode, String> {
    let checked = run_check(&target.options())?;
    let report = Report {
        connector: checked.project.rel_dir.clone(),
        protocol_version: protocol().version().to_string(),
        scenario: checked
            .scenario
            .as_ref()
            .map(|p| checked.project.relative(p).display().to_string()),
        findings: checked.findings,
        fixes: Vec::new(),
    };
    finish(&report, &checked.project, target, target.verbose)
}

pub fn fix(
    target: &Target,
    apply: bool,
    allow_dirty: bool,
    input: InputMode,
) -> Result<ExitCode, String> {
    let options = target.options();
    let project = Project::load(&options.connector)?;
    if apply && !allow_dirty {
        git::ensure_clean(&project.workspace_root)?;
    }
    let mut prompter = Prompter::stdio(input);
    let recheck = || run_check(&options).map(|c| (c.findings, c.spec));
    let run = run_fixes(&project, apply, &mut prompter, &recheck)?;
    let scenario = options
        .scenario
        .clone()
        .or_else(|| scenario::find(&project.dir, options.format))
        .map(|p| project.relative(&p).display().to_string());
    let report = Report {
        connector: project.rel_dir.clone(),
        protocol_version: protocol().version().to_string(),
        scenario,
        findings: run.findings,
        fixes: run.outcomes,
    };
    finish(&report, &project, target, target.verbose || !apply)
}

/// Prints the summary, writes the report files, and turns errors into exit code 1. Warnings
/// do not fail the run.
fn finish(
    report: &Report,
    project: &Project,
    target: &Target,
    verbose: bool,
) -> Result<ExitCode, String> {
    out(&TerminalRenderer { verbose }.render(report));
    let dir = target.out.clone().unwrap_or_else(|| project.report_dir());
    let (md, _) = report.write(&dir)?;
    out(&format!("Report: {}\n", project.relative(&md).display()));
    Ok(if report.has_errors() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

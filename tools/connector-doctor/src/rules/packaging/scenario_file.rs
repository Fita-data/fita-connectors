//! P009: a scenario file describes how to test the connector.

use crate::execution::context::Context;
use crate::finding::{Finding, Location};
use crate::scenario;

const SKELETON: &str = "version: 1\nsetup:\n  example: doctor_fixtures   # optional: cargo example that writes fixtures to the dir it gets\nconfigs:\n  - name: default\n    config: {}                # a config that works, may use \"{fixtures}/...\" paths\ninvalid_configs:\n  - name: wrong credentials\n    config: {}\n    expect_message: \"...\"     # text the failure message must contain\nread:\n  expect_records: {}          # stream: number of records\n";

pub fn check(ctx: &Context) -> Option<Finding> {
    let p = &ctx.project;
    let problem = ctx.scenario_problem.as_ref()?;
    let finding = match &ctx.scenario_file {
        Some(file) if file.is_file() => Finding::error("P009", "The scenario file cannot be used")
            .location(Some(Location {
                file: p.relative(file),
                line: None,
            }))
            .manual(format!(
                "Fix {}: {}",
                p.relative(file).display(),
                problem.lines().next().unwrap_or("")
            )),
        _ => Finding::error("P009", "The connector has no scenario file")
            .location(Some(Location {
                file: p.relative(&p.dir.join(scenario::DOCTOR_FILE)),
                line: None,
            }))
            .manual(format!(
                "Create {} with at least one valid config (synthetic data only), for example:\n\n{SKELETON}",
                scenario::DOCTOR_FILE
            )),
    };
    Some(finding.key("scenario").evidence(problem.clone()))
}

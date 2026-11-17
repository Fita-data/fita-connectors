//! C rules: `check` with valid and invalid configs.

use serde_json::{json, Value};

use super::support::{payload, skipped};
use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::execution::process::Run;
use crate::finding::Finding;

fn status(run: &Run) -> Vec<(String, Option<String>)> {
    run.of_type("CONNECTION_STATUS")
        .into_iter()
        .filter_map(|m| payload(m, "AirbyteMessage"))
        .map(|p| {
            (
                p["status"].as_str().unwrap_or("?").to_string(),
                p["message"].as_str().map(String::from),
            )
        })
        .collect()
}

const RULES: &[RuleDoc] = &[
    rule!("C001", Check, Manual, "check succeeds with a valid config",
        "Airbyte runs check when a source is created or edited. A failure blocks the setup."),
    rule!("C002", Check, Manual, "check reports FAILED, not a crash, for a bad config",
        "The UI shows the CONNECTION_STATUS message. A crash shows a generic error and exit code instead."),
    rule!("C003", Check, Manual, "check failures say what to fix",
        "The failure message is what the user sees. It should name the file, field or permission."),
];

pub struct ConnectionCheck;

impl Check for ConnectionCheck {
    fn layer(&self) -> Layer {
        Layer::Check
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        run(ctx)
    }
}

fn run(ctx: &Context) -> Vec<Finding> {
    let (Some(runner), Some(scenario)) = (ctx.runner(), ctx.scenario.as_ref()) else {
        return vec![skipped("C001", &ctx.missing_config_reason())];
    };
    let mut out = Vec::new();
    for config in &scenario.configs {
        let run = runner.check(
            &format!("check with config {}", config.name),
            &config.config,
        );
        let statuses = status(&run);
        match statuses.as_slice() {
            [(s, _)] if s == "SUCCEEDED" && run.success() => {}
            [(s, message)] => out.push(
                Finding::error("C001", format!("check fails with the valid config {}", config.name))
                    .key(config.name.clone())
                    .evidence(format!("status {s}: {}", message.clone().unwrap_or_default()))
                    .evidence(run.outcome())
                    .manual("Make check succeed for this config, or move the config to the invalid ones in the scenario."),
            ),
            _ => out.push(
                Finding::error(
                    "C001",
                    format!("check with config {} emitted {} connection statuses", config.name, statuses.len()),
                )
                .key(config.name.clone())
                .evidence(run.outcome())
                .evidence(crate::finding::truncate(&run.stdout, 400))
                .manual("Make check emit exactly one CONNECTION_STATUS message."),
            ),
        }
    }

    let mut invalid: Vec<(String, Value, Option<String>)> = scenario
        .invalid_configs
        .iter()
        .map(|c| (c.name.clone(), c.config.clone(), c.expect_message.clone()))
        .collect();
    let has_required = ctx
        .spec()
        .and_then(|s| s["required"].as_array())
        .is_some_and(|r| !r.is_empty());
    if has_required {
        invalid.push(("empty config".into(), json!({}), None));
    }
    for (name, config, expect) in invalid {
        let run = runner.check(&format!("check with invalid config {name}"), &config);
        let statuses = status(&run);
        match statuses.as_slice() {
            [(s, message)] if s == "FAILED" && run.exit_code == Some(0) => {
                let message = message.clone().unwrap_or_default();
                if let Some(expect) = expect {
                    if !message.contains(&expect) {
                        out.push(
                            Finding::error("C003", format!("The check failure for {name} does not mention `{expect}`"))
                                .key(name.clone())
                                .evidence(format!("message: {message}"))
                                .manual("Say in the failure message which file, field or permission is wrong."),
                        );
                    }
                } else if message.trim().is_empty() {
                    out.push(
                        Finding::error("C003", format!("The check failure for {name} has no message"))
                            .key(name.clone())
                            .manual("Say in the failure message what is wrong and how to fix it."),
                    );
                }
            }
            [(s, _)] if s == "SUCCEEDED" => out.push(
                Finding::error("C002", format!("check accepts the invalid config {name}"))
                    .key(name.clone())
                    .evidence(config.to_string())
                    .manual("Validate the config in check so users learn about the problem when they set up the source."),
            ),
            _ => out.push(
                Finding::error("C002", format!("check crashes instead of reporting FAILED for {name}"))
                    .key(name.clone())
                    .evidence(run.outcome())
                    .evidence(crate::finding::truncate(&run.stdout, 400))
                    .manual(
                        "Catch config errors in check and emit one CONNECTION_STATUS with status FAILED and a message, then exit 0.",
                    ),
            ),
        }
    }
    out
}

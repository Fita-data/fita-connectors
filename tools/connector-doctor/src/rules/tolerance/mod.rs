//! T rules: inputs built from the official protocol that a connector must accept.
//!
//! - [`variants`]: the catalogs and states to try.
//! - [`diagnosis`]: why an input was rejected, and the enum fix when there is one.

pub mod diagnosis;
pub mod variants;

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::support::{locate_enum, payload, skipped};
use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::execution::process::Run;
use crate::finding::{Finding, Location, Severity};
use crate::fix::plan::FixPlan;
use diagnosis::{enum_fix, unknown_variant};
use variants::{catalog_variants, state_variants, Variant};

const RULES: &[RuleDoc] = &[
    rule!("T001", Tolerance, Auto, "Accepts every valid configured catalog",
        "The platform sends catalogs with every destination sync mode, null optional fields and fields added in newer protocol versions. Rejecting one fails the sync."),
    rule!("T002", Tolerance, Manual, "Accepts every state shape the platform sends",
        "The platform passes back per-stream states with record counts, states of removed streams, or no state at all. Rejecting one fails the sync."),
    rule!("T003", Tolerance, Manual, "Accepts configs with fields it does not know",
        "Configs saved by an older or newer version of the connector may have extra fields. Rejecting them breaks upgrades."),
];

pub struct ToleranceCheck;

impl Check for ToleranceCheck {
    fn layer(&self) -> Layer {
        Layer::Tolerance
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        let (Some(runner), Some(config), Some((catalog, full))) =
            (ctx.runner(), ctx.main_config(), ctx.full_read())
        else {
            return vec![skipped("T001", &ctx.missing_config_reason())];
        };
        if !full.success() {
            return vec![skipped(
                "T001",
                "the full read with the main config fails (see R001)",
            )];
        }
        let mut failures: BTreeMap<String, Failure> = BTreeMap::new();
        let variants = catalog_variants(catalog)
            .into_iter()
            .chain(state_variants(catalog, full));
        for v in variants {
            let run = runner.read(&v.label, config, &v.catalog, v.state.as_ref());
            if run.success() && run.trace_errors().is_empty() {
                continue;
            }
            let (key, plan, location) = diagnose(ctx, &v, &run);
            failures
                .entry(format!("{}:{key}", v.rule()))
                .or_insert_with(|| Failure::new(&v, key, plan, location))
                .add(&v, &run);
        }
        let mut out: Vec<Finding> = failures.into_values().map(Failure::into_finding).collect();
        out.extend(extra_config_field(ctx, config));
        out
    }
}

/// The group a rejection belongs to, and its fix: an enum that misses official values groups
/// by enum and gets a fix; other rejections group by value or by input.
fn diagnose(ctx: &Context, v: &Variant, run: &Run) -> (String, Option<FixPlan>, Option<Location>) {
    let text = format!("{}\n{}", run.trace_errors().join("\n"), run.stderr);
    let Some((value, known)) = unknown_variant(&text) else {
        return (v.label.clone(), None, None);
    };
    match enum_fix(&value, &known) {
        Some((official, missing)) => (
            format!("enum:{official}"),
            Some(FixPlan::AddEnumVariants {
                known: known.clone(),
                missing,
                official,
            }),
            locate_enum(ctx, &known),
        ),
        None => (format!("value:{value}"), None, None),
    }
}

/// Rejected inputs grouped into one finding.
struct Failure {
    rule: &'static str,
    key: String,
    severity: Severity,
    evidence: Vec<String>,
    plan: Option<FixPlan>,
    location: Option<Location>,
}

impl Failure {
    fn new(v: &Variant, key: String, plan: Option<FixPlan>, location: Option<Location>) -> Self {
        Self {
            rule: v.rule(),
            key,
            severity: v.severity,
            evidence: Vec::new(),
            plan,
            location,
        }
    }

    fn add(&mut self, v: &Variant, run: &Run) {
        self.severity = self.severity.min(v.severity);
        self.evidence
            .push(format!("{}: {}", v.label, run.outcome()));
    }

    fn into_finding(self) -> Finding {
        let what = if self.rule == "T001" {
            "configured catalog"
        } else {
            "state"
        };
        let title = match &self.plan {
            Some(FixPlan::AddEnumVariants {
                official, missing, ..
            }) => {
                format!(
                    "Rejects valid {what}s: the enum for `{official}` misses {}",
                    missing.join(", ")
                )
            }
            _ => {
                let input = self
                    .evidence
                    .first()
                    .and_then(|e| e.split(':').next())
                    .unwrap_or("");
                format!("Rejects a valid {what}: {input}")
            }
        };
        let f = self.evidence.into_iter().take(4).fold(
            Finding::new(self.rule, self.severity, title)
                .key(self.key)
                .location(self.location),
            Finding::evidence,
        );
        match self.plan {
            Some(p) => f.auto(p),
            None if self.rule == "T001" => f.manual(
                "Parse the catalog leniently: ignore unknown fields, accept null for optional fields, and accept every value of the protocol enums.",
            ),
            None => f.manual(
                "Accept every state input: a list of STREAM states (with sourceStats), states of streams that are no longer selected, an empty list, and the legacy single object. Ignore what you do not use.",
            ),
        }
    }
}

/// T003: a config field the connector does not know must not fail check.
fn extra_config_field(ctx: &Context, config: &Value) -> Option<Finding> {
    let runner = ctx.runner()?;
    let mut extra = config.clone();
    extra
        .as_object_mut()?
        .insert("doctor_unknown_field".into(), json!("x"));
    let run = runner.check(
        "check with a config field the connector does not know",
        &extra,
    );
    let status = run
        .of_type("CONNECTION_STATUS")
        .first()
        .and_then(|m| payload(m, "AirbyteMessage"))
        .and_then(|p| p["status"].as_str().map(String::from));
    if status.as_deref() == Some("SUCCEEDED") || status.is_none() {
        return None; // no status is C001/W003's business
    }
    Some(
        Finding::warning("T003", "check fails when the config has a field the connector does not know")
            .key("extra-field")
            .evidence(run.outcome())
            .manual("Ignore unknown config fields instead of rejecting them (no deny_unknown_fields on the config type)."),
    )
}

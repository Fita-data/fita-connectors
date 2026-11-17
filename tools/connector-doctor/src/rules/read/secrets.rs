//! R013: secret config values never appear in the output. A check of its own, registered after
//! every check that runs the connector, so it sees all output.

use serde_json::Value;

use crate::execution::context::Context;
use crate::finding::Finding;
use crate::rules::{Check, Layer, RuleDoc};

/// Values shorter than this are not searched: short values show up in output by coincidence.
const MIN_SECRET_LENGTH: usize = 8;

const RULES: &[RuleDoc] = &[rule!(
    "R013",
    Read,
    Manual,
    "Secrets never appear in the output",
    "Output is stored in Airbyte logs that many people can read."
)];

pub struct SecretLeakCheck;

impl Check for SecretLeakCheck {
    fn layer(&self) -> Layer {
        Layer::Read
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        let (Some(runner), Some(spec), Some(scenario)) =
            (ctx.runner(), ctx.spec(), ctx.scenario.as_ref())
        else {
            return Vec::new();
        };
        let configs = scenario
            .configs
            .iter()
            .map(|c| &c.config)
            .chain(scenario.invalid_configs.iter().map(|c| &c.config));
        let secrets: Vec<(String, String)> = configs.flat_map(|c| secret_values(spec, c)).collect();
        let mut out = Vec::new();
        for run in runner.runs() {
            for (pointer, value) in &secrets {
                let place = if run.stdout.contains(value.as_str()) {
                    "stdout"
                } else if run.stderr.contains(value.as_str()) {
                    "stderr"
                } else {
                    continue;
                };
                out.push(
                    Finding::error("R013", format!("The secret `{pointer}` appears in the {place} of a run"))
                        .key(pointer.clone())
                        .evidence(format!("{} ({place})", run.label))
                        .manual("Never log config values marked airbyte_secret, also not inside error messages."),
                );
            }
        }
        out
    }
}

/// The secret values of a config, found with the spec: (config pointer, value). Strings and
/// numbers count; `oneOf` options are searched too.
pub fn secret_values(spec: &Value, config: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    collect(spec, config, "", &mut out);
    out
}

fn collect(spec: &Value, config: &Value, pointer: &str, out: &mut Vec<(String, String)>) {
    let present = spec["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, prop)| Some((name, prop, config.get(name)?)));
    for (name, prop, value) in present {
        let p = format!("{pointer}/{name}");
        let text = match value {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        };
        if let Some(text) = text
            .filter(|t| prop["airbyte_secret"] == true && t.chars().count() >= MIN_SECRET_LENGTH)
        {
            out.push((p.clone(), text));
        }
        if value.is_object() {
            collect(prop, value, &p, out);
            for option in prop["oneOf"].as_array().into_iter().flatten() {
                collect(option, value, &p, out);
            }
        }
    }
}

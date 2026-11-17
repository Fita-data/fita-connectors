//! W rules: every line the connector wrote, in every run, against the official protocol.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::support::{locate_serde_key, skipped};
use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::execution::process::Run;
use crate::finding::Finding;
use crate::fix::plan::FixPlan;
use crate::protocol::{normalize, protocol};

/// Definitions with a `type` discriminator, and where they sit in a message.
const DISCRIMINATED: &[(&str, &str)] = &[
    ("", "AirbyteMessage"),
    ("/trace", "AirbyteTraceMessage"),
    ("/state", "AirbyteStateMessage"),
];

const RULES: &[RuleDoc] = &[
    rule!("W001", Wire, Manual, "Every stdout line is a JSON object",
        "Airbyte reads stdout line by line as protocol messages. Plain text on stdout is dropped or fails the sync; logs must be LOG messages."),
    rule!("W002", Wire, Manual, "Messages follow the official protocol schema",
        "Wrong types or enum values make the platform reject the message."),
    rule!("W003", Wire, Auto, "Each message carries its payload under the official key",
        "The platform looks for the payload under the exact key, for example connectionStatus. Under any other key it is lost, so the message counts as missing."),
    rule!("W004", Wire, Auto, "Messages only use keys the protocol defines",
        "A key in another case style, like source_stats for sourceStats, is ignored by the platform. Unknown keys usually mean a field name bug."),
    rule!("W005", Wire, Manual, "Timestamps are in milliseconds",
        "emitted_at is milliseconds since the epoch. Seconds put records in 1970 for every destination."),
];

pub struct WireCheck;

impl Check for WireCheck {
    fn layer(&self) -> Layer {
        Layer::Wire
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        // Make sure there is output to check even if no other layer ran.
        let _ = ctx.spec_run();
        run(ctx)
    }
}

fn run(ctx: &Context) -> Vec<Finding> {
    let Some(runner) = ctx.runner() else {
        return vec![skipped("W001", &ctx.missing_config_reason())];
    };
    let runs = runner.runs();
    let mut acc = Acc::default();
    for run in &runs {
        for line in &run.lines {
            let Some(msg) = &line.value else {
                if !line.raw.trim().is_empty() {
                    acc.add(
                        "W001",
                        format!("non-json:{}", crate::finding::truncate(line.raw.trim(), 60)),
                        || Finding::error("W001", "A stdout line is not a JSON object").manual(
                            "Find the print!/println! or library that writes to stdout and turn it into a LOG message with the airbyte-protocol writer, or write to stderr.",
                        ),
                        evidence(run, line.number, &line.raw),
                    );
                }
                continue;
            };
            check_message(ctx, run, line.number, &line.raw, msg, &mut acc);
        }
    }
    acc.finish()
}

fn evidence(run: &Run, line: usize, raw: &str) -> String {
    format!(
        "{} (line {line}): {}",
        run.label,
        crate::finding::truncate(raw, 300)
    )
}

fn check_message(ctx: &Context, run: &Run, number: usize, raw: &str, msg: &Value, acc: &mut Acc) {
    let p = protocol();
    let kind = msg["type"].as_str().unwrap_or("?").to_string();

    for error in p.validate("AirbyteMessage", msg) {
        acc.add(
            "W002",
            format!("{kind}:{}", strip_values(&error)),
            || {
                Finding::error("W002", format!("A {kind} message does not match the official protocol"))
                    .manual("Fix the value at the reported path so it matches the type or enum of the official protocol.")
            },
            format!("{error} — {}", evidence(run, number, raw)),
        );
    }

    // Payload under the official key, for the message and its nested discriminated parts.
    let mut payload_renames: Vec<(String, String)> = Vec::new();
    for (pointer, definition) in DISCRIMINATED {
        let Some(node) = (if pointer.is_empty() {
            Some(msg)
        } else {
            msg.pointer(pointer)
        }) else {
            continue;
        };
        let Some(type_value) = node.get("type").and_then(Value::as_str) else {
            continue;
        };
        let Some(expected) = p.payload_key(definition, type_value) else {
            continue;
        };
        if node.get(&expected).is_some() {
            continue;
        }
        let wrong = node
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, _)| k)
            .find(|k| k.as_str() != "type" && normalize(k) == normalize(&expected))
            .cloned();
        let where_ = if pointer.is_empty() {
            "the message".to_string()
        } else {
            (*pointer).to_string()
        };
        match wrong {
            Some(wrong) => {
                payload_renames.push((pointer.to_string(), wrong.clone()));
                let location = locate_serde_key(ctx, &wrong);
                acc.add(
                    "W003",
                    format!("{definition}:{wrong}->{expected}"),
                    || {
                        Finding::error(
                            "W003",
                            format!(
                                "{type_value} payload is under `{wrong}` instead of `{expected}`"
                            ),
                        )
                        .location(location.clone())
                        .auto(FixPlan::RenameSerdeKey {
                            wrong: wrong.clone(),
                            right: expected.clone(),
                            seen_at: format!("{type_value} in {where_}"),
                        })
                    },
                    evidence(run, number, raw),
                );
            }
            None => acc.add(
                "W003",
                format!("{definition}:{type_value}:missing"),
                || {
                    Finding::error(
                        "W003",
                        format!("{type_value} message has no `{expected}` payload"),
                    )
                    .manual(format!(
                        "Emit the payload of {type_value} messages under `{expected}`."
                    ))
                },
                evidence(run, number, raw),
            ),
        }
    }

    for unknown in p.unknown_keys("AirbyteMessage", msg) {
        if payload_renames.iter().any(|(ptr, wrong)| {
            let parent = if ptr.is_empty() { "/" } else { ptr.as_str() };
            parent == unknown.parent && *wrong == unknown.key
        }) {
            continue;
        }
        let def = unknown
            .definition
            .clone()
            .unwrap_or_else(|| "message".into());
        match &unknown.official {
            Some(official) => {
                let location = locate_serde_key(ctx, &unknown.key);
                acc.add(
                    "W004",
                    format!("{def}:{}->{official}", unknown.key),
                    || {
                        Finding::error(
                            "W004",
                            format!("`{}` in {def} should be `{official}`", unknown.key),
                        )
                        .location(location.clone())
                        .auto(FixPlan::RenameSerdeKey {
                            wrong: unknown.key.clone(),
                            right: official.clone(),
                            seen_at: format!("{def} at {}", unknown.parent),
                        })
                    },
                    evidence(run, number, raw),
                );
            }
            None => acc.add(
                "W004",
                format!("{def}:{}", unknown.key),
                || {
                    Finding::warning("W004", format!("`{}` is not a field of {def}", unknown.key)).manual(
                        "Remove the field, or check the official protocol for the right name. Airbyte ignores unknown fields.",
                    )
                },
                evidence(run, number, raw),
            ),
        }
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0);
    for pointer in ["/record/emitted_at", "/trace/emitted_at"] {
        let Some(ts) = msg.pointer(pointer).and_then(Value::as_f64) else {
            continue;
        };
        let min = 946_684_800_000.0; // 2000-01-01
        if ts < min || ts > now + 86_400_000.0 {
            let hint = if ts < 1e11 {
                " It looks like seconds."
            } else {
                ""
            };
            acc.add(
                "W005",
                format!("{kind}:{pointer}"),
                || {
                    Finding::error(
                        "W005",
                        format!("{kind} emitted_at is not a current time in milliseconds"),
                    )
                    .manual(format!(
                        "Set emitted_at to milliseconds since the Unix epoch.{hint}"
                    ))
                },
                evidence(run, number, raw),
            );
        }
    }
}

/// Drops quoted values from a validation error, so the same problem on different records
/// groups into one finding.
fn strip_values(error: &str) -> String {
    let re = regex::Regex::new(r#"^(/[^:]*)?:?\s*("[^"]*"|\S+) is not"#).expect("valid regex");
    let generic = re.replace(error, "$1: value is not");
    let digits = regex::Regex::new(r"/\d+").expect("valid regex");
    digits.replace_all(&generic, "/N").into_owned()
}

/// Groups evidence by finding key and caps it.
#[derive(Default)]
struct Acc {
    findings: BTreeMap<String, Finding>,
    order: Vec<String>,
}

impl Acc {
    fn add(
        &mut self,
        rule: &'static str,
        key: String,
        make: impl FnOnce() -> Finding,
        evidence: String,
    ) {
        let id = format!("{rule}:{key}");
        let f = self.findings.entry(id.clone()).or_insert_with(|| {
            self.order.push(id.clone());
            make().key(key)
        });
        if f.evidence.len() < 3 {
            f.evidence.push(crate::finding::truncate(&evidence, 600));
        }
    }

    fn finish(mut self) -> Vec<Finding> {
        self.order
            .iter()
            .filter_map(|id| self.findings.remove(id))
            .collect()
    }
}

//! What a full read returns: it succeeds, and its records belong to configured streams, match
//! their schema, carry their keys and are what the scenario expects.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::stream::{name, pk_of, pk_paths};
use super::FullRead;
use crate::execution::process::Run;
use crate::finding::{truncate, Finding};
use crate::scenario::Scenario;

/// R001: the read exits 0, and errors come with a TRACE.
pub fn outcome(run: &Run) -> Vec<Finding> {
    let errors = run.trace_errors();
    if !run.success() {
        let f = if errors.is_empty() {
            Finding::error("R001", "read fails without a TRACE error").manual(
                "On failure, emit a TRACE message of type ERROR that says what went wrong, then exit non-zero.",
            )
        } else {
            Finding::error("R001", "read fails with the main config")
                .manual("Fix the read, or if the config is wrong, fix the scenario config.")
        };
        return vec![f
            .key("fails")
            .evidence(run.outcome())
            .evidence(truncate(&run.stderr, 400))];
    }
    if errors.is_empty() {
        return Vec::new();
    }
    vec![Finding::error("R001", "read exits 0 but reported an error")
        .key("error-but-success")
        .evidence(errors.join(" | "))
        .manual("Exit non-zero after emitting an ERROR trace, so the platform marks the attempt as failed.")]
}

/// R002: records of streams that were not configured.
pub fn unknown_streams(read: &FullRead) -> Vec<Finding> {
    let configured: BTreeSet<&str> = read.streams.iter().map(|s| name(s)).collect();
    read.records
        .keys()
        .filter(|n| !configured.contains(n.as_str()))
        .map(|n| {
            Finding::error(
                "R002",
                format!("Records of `{n}`, which is not in the configured catalog"),
            )
            .key(n.clone())
            .manual("Only read the streams in the configured catalog passed to read.")
        })
        .collect()
}

/// R003, R004 and R008 for one stream.
pub fn records(stream: &Value, records: &[(usize, Value)], scenario: &Scenario) -> Vec<Finding> {
    let mut out = Vec::new();
    if scenario.validate_schema {
        out.extend(schema(stream, records));
    }
    out.extend(keys(stream, records));
    out.extend(expectations(stream, records, scenario));
    out
}

/// The part of a validation error that names the problem, without the value.
fn kind_of(error: &str) -> String {
    error.rsplit(" is not ").next().unwrap_or(error).to_string()
}

/// R003: records that do not match the stream schema, grouped by path and problem.
fn schema(stream: &Value, records: &[(usize, Value)]) -> Vec<Finding> {
    let Ok(validator) = jsonschema::draft7::new(&stream["json_schema"]) else {
        return Vec::new();
    };
    let mut grouped: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    for e in records
        .iter()
        .flat_map(|(_, data)| validator.iter_errors(data))
    {
        let path = e.instance_path().to_string();
        let entry = grouped
            .entry(format!("{path}: {}", kind_of(&e.to_string())))
            .or_default();
        entry.0 += 1;
        if entry.1.len() < 3 {
            entry.1.push(format!("{path}: {e}"));
        }
    }
    let name = name(stream);
    grouped
        .into_iter()
        .map(|(key, (count, examples))| {
            let at = key.split(':').next().unwrap_or("");
            examples.into_iter().fold(
                Finding::error(
                    "R003",
                    format!("{count} record(s) of `{name}` do not match the schema at {at}"),
                )
                .key(format!("{name}:{key}"))
                .manual("Change the value mapping or the stream schema so they agree."),
                Finding::evidence,
            )
        })
        .collect()
}

/// R004: primary keys present and unique.
fn keys(stream: &Value, records: &[(usize, Value)]) -> Vec<Finding> {
    let paths = pk_paths(stream);
    if paths.is_empty() {
        return Vec::new();
    }
    let name = name(stream);
    let mut seen = BTreeSet::new();
    let mut missing = 0;
    let mut repeated = Vec::new();
    for (_, data) in records {
        match pk_of(data, &paths).map(|k| Value::Array(k).to_string()) {
            None => missing += 1,
            Some(k) if !seen.insert(k.clone()) && repeated.len() < 3 => repeated.push(k),
            Some(_) => {}
        }
    }
    let mut out = Vec::new();
    if missing > 0 {
        out.push(
            Finding::error(
                "R004",
                format!("{missing} record(s) of `{name}` have no primary key value"),
            )
            .key(format!("{name}:missing"))
            .manual("Always set the primary key fields, or change the declared key."),
        );
    }
    if !repeated.is_empty() {
        out.push(
            repeated.into_iter().fold(
                Finding::error("R004", format!("`{name}` repeats primary key values"))
                    .key(format!("{name}:dup"))
                    .manual("Make the declared primary key unique per record."),
                |f, k| f.evidence(format!("key {k}")),
            ),
        );
    }
    out
}

/// R008: the record count the scenario expects, or at least one record.
fn expectations(
    stream: &Value,
    records: &[(usize, Value)],
    scenario: &Scenario,
) -> Option<Finding> {
    let name = name(stream);
    match scenario.expect_records.get(name) {
        Some(expected) if *expected != records.len() as u64 => Some(
            Finding::error(
                "R008",
                format!(
                    "`{name}` returned {} records, the scenario expects {expected}",
                    records.len()
                ),
            )
            .key(format!("{name}:count"))
            .manual(
                "Find why records are missing or extra, or update expect_records in the scenario.",
            ),
        ),
        None if records.is_empty() && !scenario.empty_streams.iter().any(|e| e == name) => Some(
            Finding::error("R008", format!("`{name}` returned no records"))
                .key(format!("{name}:empty"))
                .manual(
                    "Check why the stream is empty, or list it in empty_streams in the scenario.",
                ),
        ),
        _ => None,
    }
}

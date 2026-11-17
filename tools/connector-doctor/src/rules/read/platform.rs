//! The runs the Airbyte platform makes around a read: the next sync gets the final state
//! (R009), a failed attempt is retried from a checkpoint (R010), and the same data read twice
//! must give the same keys (R012).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use super::stream::{is_resumable, name, pk_of, pk_paths, records_by_stream, Records};
use super::FullRead;
use crate::execution::context::Context;
use crate::execution::runner::Runner;
use crate::finding::{truncate, Finding};
use crate::rules::support::{payload, stream_states};

pub struct Platform<'a> {
    pub runner: &'a Runner,
    pub config: &'a Value,
    pub read: &'a FullRead<'a>,
}

/// How a record is compared across runs: its primary key, or the whole record without one.
fn identity(data: &Value, paths: &[Vec<String>]) -> Value {
    if paths.is_empty() {
        data.clone()
    } else {
        Value::Array(pk_of(data, paths).unwrap_or_default())
    }
}

impl Platform<'_> {
    /// R009: the final states of this read, passed to the next one, must not skip records.
    pub fn next_sync(&self) -> Vec<Finding> {
        let last: BTreeMap<String, Value> = stream_states(self.read.run)
            .into_iter()
            .map(|(name, state)| (name, state.clone()))
            .collect();
        if last.is_empty() {
            return Vec::new();
        }
        let states = Value::Array(last.values().cloned().collect());
        let next = self.runner.read(
            "read with the final state of the previous sync",
            self.config,
            self.read.catalog,
            Some(&states),
        );
        if !next.success() {
            return vec![Finding::error("R009", "The next sync fails when it gets the final state of the previous one")
                .key("fails")
                .evidence(next.outcome())
                .manual("Accept the state the connector emitted at the end of a read as input to the next read.")];
        }
        let again = records_by_stream(&next);
        self.read
            .records
            .iter()
            .filter_map(|(name, first)| {
                let second = again.get(name).map(Vec::len).unwrap_or(0);
                (second < first.len()).then(|| {
                    let state = last.get(name).map(|s| truncate(&s.to_string(), 200)).unwrap_or_default();
                    Finding::error("R009", format!("The next full refresh sync of `{name}` reads {second} of {} records", first.len()))
                        .key(name.clone())
                        .evidence(format!("final state passed back: {state}"))
                        .manual(
                            "Make the final state of a full refresh read mean \"done\": emit {\"__ab_full_refresh_sync_complete\": true} \
                             (or an empty state) at the end, and start from the beginning when you get it back.",
                        )
                })
            })
            .collect()
    }

    /// R010: a resumable stream restarted from a middle checkpoint reads exactly the records
    /// that came after it.
    pub fn resume(&self) -> Vec<Finding> {
        self.read
            .streams
            .iter()
            .filter(|s| is_resumable(s))
            .filter_map(|s| self.resume_stream(s))
            .collect()
    }

    fn checkpoints(&self, stream: &str) -> Vec<(usize, &Value)> {
        self.read
            .run
            .messages()
            .enumerate()
            .filter(|(_, m)| m["type"] == "STATE")
            .filter_map(|(i, m)| {
                let state = payload(m, "AirbyteMessage")?;
                let s = payload(state, "AirbyteStateMessage")?;
                (s["stream_descriptor"]["name"] == stream).then_some((i, state))
            })
            .collect()
    }

    fn resume_stream(&self, stream: &Value) -> Option<Finding> {
        let name = name(stream);
        let checkpoints = self.checkpoints(name);
        if checkpoints.len() < 2 {
            return None;
        }
        let (at, state) = checkpoints[(checkpoints.len() - 1) / 2];
        let paths = pk_paths(stream);
        let want: Vec<Value> = self
            .read
            .records_of(stream)
            .iter()
            .filter(|(i, _)| *i > at)
            .map(|(_, d)| identity(d, &paths))
            .collect();
        let resumed = self.runner.read(
            &format!("read of `{name}` resumed from a checkpoint"),
            self.config,
            &Context::catalog_for(&[stream]),
            Some(&json!([state])),
        );
        let have: Vec<Value> = records_by_stream(&resumed)
            .remove(name)
            .unwrap_or_default()
            .iter()
            .map(|(_, d)| identity(d, &paths))
            .collect();
        (!resumed.success() || want != have).then(|| {
            Finding::error("R010", format!("Resuming `{name}` from a checkpoint reads {} records, {} were left", have.len(), want.len()))
                .key(name.to_string())
                .evidence(format!("state: {}", truncate(&state.to_string(), 200)))
                .evidence(resumed.outcome())
                .manual("When a read gets a checkpoint state, continue right after the last record that state covers.")
        })
    }

    /// R012: reading the same data again gives the same primary keys.
    pub fn stable_keys(&self) -> Vec<Finding> {
        let keyed: Vec<(&Value, Vec<Vec<String>>)> = self
            .read
            .streams
            .iter()
            .map(|s| (*s, pk_paths(s)))
            .filter(|(_, paths)| !paths.is_empty())
            .collect();
        if keyed.is_empty() {
            return Vec::new();
        }
        let again = self.runner.read(
            "second full read to compare primary keys",
            self.config,
            self.read.catalog,
            None,
        );
        let second = records_by_stream(&again);
        let keys = |records: Option<&Records>, paths: &[Vec<String>]| -> BTreeSet<String> {
            records
                .into_iter()
                .flatten()
                .filter_map(|(_, d)| pk_of(d, paths))
                .map(|k| Value::Array(k).to_string())
                .collect()
        };
        keyed
            .into_iter()
            .filter_map(|(stream, paths)| {
                let name = name(stream);
                let a = keys(self.read.records.get(name), &paths);
                let b = keys(second.get(name), &paths);
                (a != b).then(|| {
                    let only: Vec<&String> = a.symmetric_difference(&b).take(3).collect();
                    Finding::error("R012", format!("Primary keys of `{name}` change between two reads of the same data"))
                        .key(name.to_string())
                        .evidence(format!("keys in only one read: {only:?}"))
                        .manual("Derive the primary key from the data, not from time, random values or read order.")
                })
            })
            .collect()
    }
}

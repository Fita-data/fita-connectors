//! R rules: a full read of the selected streams, and the runs the platform makes around it.
//!
//! - [`content`]: what the records are (R001 to R004, R008).
//! - [`checkpoints`]: states and statuses around the records (R005, R006, R007, R011).
//! - [`platform`]: the next sync, a resumed attempt and a second read (R009, R010, R012).
//! - [`secrets`]: secrets in any output (R013), a check of its own because it runs last.

pub mod checkpoints;
pub mod content;
pub mod platform;
pub mod secrets;
pub mod stream;

use std::collections::BTreeMap;

use serde_json::Value;

pub use secrets::SecretLeakCheck;

use super::support::skipped;
use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::execution::process::Run;
use crate::finding::Finding;
use stream::{records_by_stream, Records};

const RULES: &[RuleDoc] = &[
    rule!("R001", Read, Manual, "read exits 0 with a valid config, and failures carry a TRACE error",
        "A failed read without a TRACE error shows the user only an exit code."),
    rule!("R002", Read, Manual, "Records belong to configured streams",
        "Records of streams that were not selected are dropped or fail the sync."),
    rule!("R003", Read, Manual, "Records match their stream schema",
        "Destinations type columns from the schema. Values of another type are nulled or fail the load."),
    rule!("R004", Read, Manual, "Primary keys are present and unique",
        "Dedup destinations drop or merge records with missing or repeated keys."),
    rule!("R005", Read, Manual, "Each stream ends with a state message",
        "The platform commits data up to the last state. Without one nothing is checkpointed."),
    rule!("R006", Read, Manual, "Each stream reports its status",
        "The platform shows per-stream progress and decides which streams completed from STARTED and COMPLETE status messages."),
    rule!("R007", Read, Manual, "State messages carry correct record counts",
        "The platform checks sourceStats.recordCount against what the destination received to detect lost records."),
    rule!("R008", Read, Manual, "Streams return the records the scenario expects",
        "Catches streams that silently return nothing."),
    rule!("R009", Read, Manual, "The next sync reads everything again",
        "For full refresh, state only resumes a failed attempt of the same job. If the final state makes the next sync skip records, every sync after the first is empty."),
    rule!("R010", Read, Manual, "Resuming from a checkpoint continues where it stopped",
        "When an attempt fails the platform retries from the last state. Records after it must be read exactly once."),
    rule!("R011", Read, Manual, "Streams that checkpoint declare is_resumable",
        "Without is_resumable the platform restarts a failed full refresh from the beginning, so the checkpoints are useless."),
    rule!("R012", Read, Manual, "Primary keys are stable across runs",
        "Keys that change between runs create duplicates in dedup destinations."),
];

pub struct ReadCheck;

impl Check for ReadCheck {
    fn layer(&self) -> Layer {
        Layer::Read
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        let (Some((catalog, run)), Some(runner), Some(scenario)) =
            (ctx.full_read(), ctx.runner(), ctx.scenario.as_ref())
        else {
            return vec![skipped("R001", &ctx.missing_config_reason())];
        };
        let read = FullRead::new(catalog, run);
        let mut out = content::outcome(run);
        if !run.success() {
            return out;
        }
        out.extend(content::unknown_streams(&read));
        for stream in &read.streams {
            let records = read.records_of(stream);
            out.extend(content::records(stream, records, scenario));
            out.extend(checkpoints::check(stream, run, records));
        }
        let platform = platform::Platform {
            runner,
            config: scenario
                .main_config()
                .expect("a full read needs the main config"),
            read: &read,
        };
        out.extend(platform.next_sync());
        out.extend(platform.resume());
        out.extend(platform.stable_keys());
        out
    }
}

/// The full read every read rule starts from.
pub struct FullRead<'a> {
    pub catalog: &'a Value,
    pub run: &'a Run,
    /// The configured streams.
    pub streams: Vec<&'a Value>,
    pub records: BTreeMap<String, Records>,
}

impl<'a> FullRead<'a> {
    pub fn new(catalog: &'a Value, run: &'a Run) -> Self {
        Self {
            catalog,
            run,
            streams: catalog["streams"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| &c["stream"])
                .collect(),
            records: records_by_stream(run),
        }
    }

    pub fn records_of(&self, stream: &Value) -> &[(usize, Value)] {
        self.records
            .get(stream::name(stream))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

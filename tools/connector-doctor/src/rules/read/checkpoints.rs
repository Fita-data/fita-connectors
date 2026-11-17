//! States and stream statuses around the records of a stream: the stream ends with a state
//! (R005), reports STARTED and COMPLETE (R006), counts its records in states (R007), and
//! declares is_resumable when it checkpoints (R011).

use serde_json::Value;

use super::stream::{is_incremental, is_resumable, name};
use crate::execution::process::Run;
use crate::finding::Finding;
use crate::rules::support::payload;

/// What happened to one stream in a read, by message index.
pub struct Timeline<'a> {
    pub name: &'a str,
    pub records: &'a [(usize, Value)],
    /// State messages of the stream.
    pub states: Vec<(usize, &'a Value)>,
    /// STREAM_STATUS values of the stream.
    pub statuses: Vec<(usize, String)>,
}

impl<'a> Timeline<'a> {
    pub fn of(name: &'a str, run: &'a Run, records: &'a [(usize, Value)]) -> Self {
        let mut timeline = Self {
            name,
            records,
            states: Vec::new(),
            statuses: Vec::new(),
        };
        for (i, m) in run.messages().enumerate() {
            match m["type"].as_str() {
                Some("STATE") => timeline.add_state(i, m),
                Some("TRACE") => timeline.add_status(i, m),
                _ => {}
            }
        }
        timeline
    }

    fn add_state(&mut self, i: usize, message: &'a Value) {
        let Some(state) = payload(message, "AirbyteMessage") else {
            return;
        };
        let stream = payload(state, "AirbyteStateMessage");
        if stream.is_some_and(|s| s["stream_descriptor"]["name"] == self.name) {
            self.states.push((i, state));
        }
    }

    fn add_status(&mut self, i: usize, message: &Value) {
        let status = payload(message, "AirbyteMessage")
            .filter(|t| t["type"] == "STREAM_STATUS")
            .and_then(|t| payload(t, "AirbyteTraceMessage"))
            .filter(|s| s["stream_descriptor"]["name"] == self.name);
        if let Some(s) = status {
            self.statuses
                .push((i, s["status"].as_str().unwrap_or("?").to_string()));
        }
    }

    fn first_record(&self) -> Option<usize> {
        self.records.first().map(|r| r.0)
    }

    fn last_record(&self) -> Option<usize> {
        self.records.last().map(|r| r.0)
    }
}

pub fn check(stream: &Value, run: &Run, records: &[(usize, Value)]) -> Vec<Finding> {
    let t = Timeline::of(name(stream), run, records);
    let mut out = Vec::new();
    out.extend(ends_with_state(&t, is_resumable(stream)));
    out.extend(statuses(&t));
    out.extend(record_counts(&t));
    out.extend(declares_resumable(&t, stream));
    out
}

/// R005: a state after the last record. An error for resumable streams, which need it to resume.
fn ends_with_state(t: &Timeline, resumable: bool) -> Option<Finding> {
    let last = t.last_record()?;
    if t.states.last().is_some_and(|(i, _)| *i > last) {
        return None;
    }
    let title = format!("`{}` emits records after its last state", t.name);
    let f = if resumable {
        Finding::error("R005", title)
    } else {
        Finding::warning("R005", title)
    };
    Some(
        f.key(t.name.to_string())
            .manual("Emit a STATE message for the stream after its last record."),
    )
}

/// R006: STARTED before the first record, COMPLETE after the last.
fn statuses(t: &Timeline) -> Vec<Finding> {
    let (Some(first), Some(last)) = (t.statuses.first(), t.statuses.last()) else {
        return vec![Finding::warning("R006", "Streams do not report their status")
            .key("none")
            .evidence(format!("no STREAM_STATUS trace for `{}`", t.name))
            .manual("Emit STREAM_STATUS traces: STARTED before the first record, RUNNING with it, COMPLETE after the last state.")];
    };
    let mut out = Vec::new();
    if first.1 != "STARTED" || t.first_record().is_some_and(|r| first.0 > r) {
        out.push(
            Finding::error(
                "R006",
                format!(
                    "`{}` does not report STARTED before its first record",
                    t.name
                ),
            )
            .key(format!("{}:started", t.name))
            .manual("Emit STARTED before reading the stream."),
        );
    }
    if last.1 != "COMPLETE" || t.last_record().is_some_and(|r| last.0 < r) {
        let seen: Vec<&str> = t.statuses.iter().map(|s| s.1.as_str()).collect();
        out.push(
            Finding::error(
                "R006",
                format!(
                    "`{}` does not report COMPLETE after its last record",
                    t.name
                ),
            )
            .key(format!("{}:complete", t.name))
            .evidence(format!("statuses: {}", seen.join(", ")))
            .manual("Emit COMPLETE after the last record and state of the stream."),
        );
    }
    out
}

/// R007: `sourceStats.recordCount` on every state, equal to the records since the previous one.
fn record_counts(t: &Timeline) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut previous = 0usize;
    let mut missing = false;
    for (i, state) in &t.states {
        let since = t
            .records
            .iter()
            .filter(|(r, _)| *r > previous && *r < *i)
            .count();
        previous = *i;
        match state.get("sourceStats").and_then(|s| s["recordCount"].as_f64()) {
            None => missing = true,
            Some(n) if (n - since as f64).abs() > 0.5 => out.push(
                Finding::error("R007", format!("A state of `{}` counts {n} records, {since} were emitted since the previous one", t.name))
                    .key(format!("{}:count", t.name))
                    .manual("Set sourceStats.recordCount to the number of records of the stream since its previous state."),
            ),
            Some(_) => {}
        }
    }
    if missing {
        out.push(
            Finding::warning("R007", "State messages have no sourceStats.recordCount")
                .key("missing")
                .evidence(format!("stream `{}`", t.name))
                .manual("Add sourceStats.recordCount (a float) to every state: records of the stream since its previous state."),
        );
    }
    out
}

/// R011: checkpoints only help if the platform knows the stream can resume.
fn declares_resumable(t: &Timeline, stream: &Value) -> Option<Finding> {
    let undeclared = t.states.len() >= 2 && !is_resumable(stream) && !is_incremental(stream);
    undeclared.then(|| {
        Finding::warning("R011", format!("`{}` checkpoints but does not declare is_resumable", t.name))
            .key(t.name.to_string())
            .evidence(format!("{} state messages in one read", t.states.len()))
            .manual("Set is_resumable: true and source_defined_cursor: true on the stream, and make the final state mark the read as complete so the next sync starts over.")
    })
}

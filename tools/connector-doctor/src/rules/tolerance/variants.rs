//! The inputs to try: catalogs and states built from the official protocol, each one a shape
//! the Airbyte platform may send.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::execution::process::Run;
use crate::finding::Severity;
use crate::protocol::protocol;
use crate::rules::support::stream_states;

/// An input to try, and whether rejecting it is an error or only a warning.
pub struct Variant {
    pub label: String,
    pub severity: Severity,
    pub catalog: Value,
    /// The state file; `None` for catalog variants.
    pub state: Option<Value>,
}

impl Variant {
    /// T002 for state variants, T001 for catalog variants.
    pub fn rule(&self) -> &'static str {
        if self.state.is_some() {
            "T002"
        } else {
            "T001"
        }
    }
}

fn with_streams(catalog: &Value, edit: impl Fn(&mut Map<String, Value>)) -> Value {
    let mut c = catalog.clone();
    for s in c["streams"].as_array_mut().into_iter().flatten() {
        if let Some(o) = s.as_object_mut() {
            edit(o);
        }
    }
    c
}

/// Every destination sync mode, optional fields as null, and fields from a newer protocol.
pub fn catalog_variants(catalog: &Value) -> Vec<Variant> {
    let p = protocol();
    let mut out = Vec::new();
    for mode in p.enum_values("DestinationSyncMode") {
        let c = with_streams(catalog, |s| {
            s.insert("destination_sync_mode".into(), json!(mode));
            if mode.ends_with("dedup") {
                let pk = s["stream"]["source_defined_primary_key"].clone();
                s.insert(
                    "primary_key".into(),
                    if pk.is_null() { json!([]) } else { pk },
                );
            }
        });
        out.push(Variant {
            label: format!("read with destination_sync_mode {mode}"),
            severity: Severity::Error,
            catalog: c,
            state: None,
        });
    }
    // Optional fields present as null, the way Airbyte's Python tooling writes catalogs.
    let (stream_fields, stream_required) = p.fields("AirbyteStream");
    let (configured_fields, configured_required) = p.fields("ConfiguredAirbyteStream");
    let nulls = with_streams(catalog, |s| {
        for f in configured_fields
            .iter()
            .filter(|f| !configured_required.contains(f))
        {
            s.entry(f.clone()).or_insert(Value::Null);
        }
        s.get_mut("stream")
            .and_then(Value::as_object_mut)
            .into_iter()
            .for_each(|stream| {
                for f in stream_fields
                    .iter()
                    .filter(|f| !stream_required.contains(f))
                {
                    stream.entry(f.clone()).or_insert(Value::Null);
                }
            });
    });
    out.push(Variant {
        label: "read with optional catalog fields set to null".into(),
        severity: Severity::Error,
        catalog: nulls,
        state: None,
    });
    let mut future = with_streams(catalog, |s| {
        s.insert("doctor_future_field".into(), json!(1));
        if let Some(stream) = s.get_mut("stream").and_then(Value::as_object_mut) {
            stream.insert("doctor_future_field".into(), json!({"nested": true}));
        }
    });
    future["doctor_future_field"] = json!("x");
    out.push(Variant {
        label: "read with catalog fields from a newer protocol".into(),
        severity: Severity::Error,
        catalog: future,
        state: None,
    });
    out
}

/// No state, states with stats, a state of a removed stream, and the legacy object.
pub fn state_variants(catalog: &Value, full: &Run) -> Vec<Variant> {
    let mut last: BTreeMap<String, Value> = BTreeMap::new();
    for (name, state) in stream_states(full) {
        last.insert(name, state.clone());
    }
    let mut out = vec![Variant {
        label: "read with an empty state list".into(),
        severity: Severity::Error,
        catalog: catalog.clone(),
        state: Some(json!([])),
    }];
    if !last.is_empty() {
        let with_stats: Vec<Value> = last
            .values()
            .map(|s| {
                let mut s = s.clone();
                s["sourceStats"] = json!({"recordCount": 1.0});
                s["destinationStats"] = json!({"recordCount": 1.0});
                if let Some(d) = s.pointer_mut("/stream/stream_descriptor") {
                    d["namespace"] = Value::Null;
                }
                s
            })
            .collect();
        out.push(Variant {
            label: "read with states that carry source and destination stats".into(),
            severity: Severity::Error,
            catalog: catalog.clone(),
            state: Some(Value::Array(with_stats)),
        });
    }
    out.push(Variant {
        label: "read with the state of a stream that is no longer selected".into(),
        severity: Severity::Error,
        catalog: catalog.clone(),
        state: Some(json!([{
            "type": "STREAM",
            "stream": {"stream_descriptor": {"name": "doctor_removed_stream"}, "stream_state": {"x": 1}}
        }])),
    });
    out.push(Variant {
        label: "read with a legacy state object".into(),
        severity: Severity::Warning,
        catalog: catalog.clone(),
        state: Some(json!({})),
    });
    out
}

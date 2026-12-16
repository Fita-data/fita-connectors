//! Helpers shared by the unit tests: fake sources, a temporary directory for input files, and a
//! way to run the runner in memory and read back its messages.

mod sources;

use std::path::PathBuf;
use std::process::ExitCode;

use airbyte_protocol::*;
use serde_json::{json, Value};
use tempfile::TempDir;

pub use sources::{Fake, Plain};

pub fn stream(name: &str) -> AirbyteStream {
    AirbyteStream {
        name: name.into(),
        json_schema: json!({"type": "object"}),
        supported_sync_modes: vec![SyncMode::FullRefresh],
        source_defined_primary_key: None,
        namespace: None,
        source_defined_cursor: None,
        is_resumable: None,
    }
}

pub struct Files {
    dir: TempDir,
}

impl Files {
    pub fn new() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
        }
    }

    pub fn write(&self, name: &str, text: &str) -> String {
        let path = self.path(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    pub fn path(&self, name: &str) -> String {
        let path: PathBuf = self.dir.path().join(name);
        path.to_str().unwrap().to_string()
    }

    pub fn catalog(&self, streams: &[&str]) -> String {
        let streams: Vec<Value> = streams
            .iter()
            .map(|name| {
                json!({
                    "stream": {"name": name, "json_schema": {}, "supported_sync_modes": ["full_refresh"]},
                    "sync_mode": "full_refresh"
                })
            })
            .collect();
        self.write("catalog.json", &json!({ "streams": streams }).to_string())
    }
}

/// Runs `source` in memory with `args` after the program name: the exit code and every message.
pub fn run_source<S: Source>(source: &S, args: &[&str]) -> (ExitCode, Vec<AirbyteMessage>) {
    let mut out = MessageWriter::new(Vec::new());
    let argv = std::iter::once("fake-source").chain(args.iter().copied());
    let code = run_with(source, "fake-source", "1.2.3", argv, &mut out);
    let text = String::from_utf8(out.into_inner()).unwrap();
    let messages = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    (code, messages)
}

pub fn only(messages: &[AirbyteMessage]) -> &AirbyteMessage {
    let [message] = messages else {
        panic!("expected one message, got {messages:?}");
    };
    message
}

pub fn last_error(messages: &[AirbyteMessage]) -> &ErrorTrace {
    let Some(AirbyteMessage::Trace { trace }) = messages.last() else {
        panic!("expected a TRACE last, got {messages:?}");
    };
    trace.error.as_ref().unwrap()
}

pub fn record_data(messages: &[AirbyteMessage]) -> Vec<(String, Value)> {
    messages
        .iter()
        .filter_map(|m| match m {
            AirbyteMessage::Record { record } => Some((record.stream.clone(), record.data.clone())),
            _ => None,
        })
        .collect()
}

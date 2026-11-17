//! A tiny source built on the broken protocol crate.

use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use proto::{emit, AirbyteMessage, Catalog, ConfiguredCatalog, ConnectionStatus, Record, Spec};
use serde_json::{json, Value};

fn spec() -> Value {
    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "Demo",
        "type": "object",
        "required": ["api_token"],
        "properties": {
            "api_token": {"type": "string", "description": "Token for the demo API."},
            "rows": {"type": "integer", "title": "Rows", "description": "Rows to emit.", "default": 3}
        }
    })
}

fn arg(args: &[String], name: &str) -> Option<Value> {
    let path = args.iter().position(|a| a == name).and_then(|i| args.get(i + 1))?;
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let config = arg(&args, "--config").unwrap_or(json!({}));
    match args.get(1).map(String::as_str) {
        Some("spec") => emit(&AirbyteMessage::Spec {
            spec: Spec {
                connection_specification: spec(),
                documentation_url: "https://docs.example.com/demo".into(),
            },
        }),
        Some("check") => {
            let ok = config["api_token"].as_str().is_some_and(|t| !t.is_empty());
            emit(&AirbyteMessage::ConnectionStatus {
                connection_status: ConnectionStatus {
                    status: if ok { "SUCCEEDED" } else { "FAILED" }.into(),
                    message: (!ok).then(|| "api_token is missing".to_string()),
                },
            });
        }
        Some("discover") => emit(&AirbyteMessage::Catalog {
            catalog: Catalog {
                streams: vec![json!({
                    "name": "items",
                    "json_schema": {"type": "object", "properties": {"id": {"type": "integer"}}},
                    "supported_sync_modes": ["full_refresh"],
                    "source_defined_primary_key": [["id"]]
                })],
            },
        }),
        Some("read") => {
            let catalog: ConfiguredCatalog = match serde_json::from_value(arg(&args, "--catalog").unwrap_or_default()) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("Invalid catalog: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
            for configured in catalog.streams.iter().filter(|s| s.stream.name == "items") {
                let _ = configured;
                let rows = config["rows"].as_u64().unwrap_or(3);
                for id in 1..=rows {
                    emit(&AirbyteMessage::Record {
                        record: Record { stream: "items".into(), data: json!({"id": id}), emitted_at: now },
                    });
                }
                emit(&AirbyteMessage::State {
                    state: json!({
                        "type": "STREAM",
                        "stream": {"stream_descriptor": {"name": "items"}, "stream_state": {}},
                        "sourceStats": {"recordCount": rows as f64}
                    }),
                });
            }
        }
        _ => return ExitCode::from(2),
    }
    ExitCode::SUCCESS
}

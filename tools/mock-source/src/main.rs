//! A source connector that follows the Airbyte protocol, except for the faults listed in its
//! config. connector-doctor's tests run it with one fault at a time and check that the matching
//! rule fires, and with no faults and check that nothing fires.
//!
//! Streams: `users` (resumable, checkpoints every `state_every` records) and `orders` (not
//! resumable, one final state). All JSON is written by hand on purpose: this binary must be able
//! to break the protocol.

use std::collections::HashSet;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

const COMPLETE: &str = "__ab_full_refresh_sync_complete";

struct Mock {
    faults: HashSet<String>,
    config: Value,
}

impl Mock {
    fn has(&self, fault: &str) -> bool {
        self.faults.contains(fault)
    }

    fn emit(&self, v: Value) {
        println!("{v}");
    }

    fn now(&self) -> f64 {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0);
        if self.has("future_timestamp") {
            return ms * 1000.0;
        }
        if self.has("seconds_timestamp") {
            (ms / 1000.0).floor()
        } else {
            ms
        }
    }

    fn log(&self, message: &str) {
        let level = if self.has("bad_log_level") {
            "VERBOSE"
        } else {
            "INFO"
        };
        self.emit(json!({"type": "LOG", "log": {"level": level, "message": message}}));
    }

    fn error(&self, message: &str, failure: &str) -> ExitCode {
        if !self.has("fail_without_trace") {
            self.emit(json!({"type": "TRACE", "trace": {
                "type": "ERROR", "emitted_at": self.now(),
                "error": {"message": message, "failure_type": failure}
            }}));
        }
        ExitCode::FAILURE
    }

    fn status(&self, stream: &str, status: &str) {
        if self.has("no_stream_status") {
            return;
        }
        self.emit(json!({"type": "TRACE", "trace": {
            "type": "STREAM_STATUS", "emitted_at": self.now(),
            "stream_status": {"stream_descriptor": {"name": stream}, "status": status}
        }}));
    }

    fn state(&self, stream: &str, blob: Value, count: usize) {
        let count = if self.has("wrong_count") {
            count + 1
        } else {
            count
        } as f64;
        let stats_key = if self.has("snake_source_stats") {
            "source_stats"
        } else {
            "sourceStats"
        };
        let mut state = json!({
            "type": "STREAM",
            "stream": {"stream_descriptor": {"name": stream}, "stream_state": blob}
        });
        state[stats_key] = json!({"recordCount": count});
        self.emit(json!({"type": "STATE", "state": state}));
    }

    fn spec(&self) -> ExitCode {
        if self.has("spec_missing") {
            return ExitCode::SUCCESS;
        }
        let mut api_key = json!({"type": "string", "title": "API key", "description": "Key for the mock API.", "airbyte_secret": true});
        if self.has("unmarked_secret") {
            api_key.as_object_mut().map(|o| o.remove("airbyte_secret"));
        }
        let method = |name: &str| json!({"type": "string", "const": name, "title": "Method", "description": "How to sign in."});
        let mut auth = json!({
            "type": "object", "title": "Authentication", "description": "How to sign in.",
            "oneOf": [
                {"title": "Token", "properties": {
                    "method": method("token"),
                    "token": {"type": "string", "title": "Token", "description": "Sign-in token.", "airbyte_secret": true}
                }},
                {"title": "Anonymous", "properties": {"method": {"type": "string", "enum": ["anonymous"], "title": "Method", "description": "How to sign in."}}}
            ]
        });
        if self.has("spec_oneof_no_const") {
            auth["oneOf"][1]["properties"]["method"]
                .as_object_mut()
                .map(|o| o.remove("enum"));
        }
        let mut records = json!({"type": "integer", "title": "Records", "description": "Users to emit.", "default": 6});
        if self.has("spec_no_title") {
            records.as_object_mut().map(|o| o.remove("title"));
        }
        if self.has("spec_no_description") {
            records.as_object_mut().map(|o| o.remove("description"));
        }
        if self.has("spec_bad_default") {
            records["default"] = json!("six");
        }
        let mut conn = json!({
            "$schema": "http://json-schema.org/draft-07/schema#",
            "title": "Mock source",
            "type": "object",
            "required": ["api_key"],
            "properties": {
                "api_key": api_key,
                "pin": {"type": "integer", "title": "PIN", "description": "Numeric secret.", "airbyte_secret": true},
                "records": records,
                "state_every": {"type": "integer", "title": "State every", "description": "Records between checkpoints.", "default": 2},
                "faults": {"type": "array", "title": "Faults", "description": "Rules to break.", "items": {"type": "string"}},
                "auth": auth
            }
        });
        if self.has("spec_invalid_schema") {
            conn["type"] = json!("objekt");
        }
        if self.has("spec_required_missing") {
            conn["required"] = json!(["api_key", "region"]);
        }
        if self.has("spec_secret_object") {
            conn["properties"]["settings"] = json!({"type": "object", "title": "Settings", "description": "Options.", "airbyte_secret": true});
        }
        if self.has("spec_invalid_property") {
            conn["properties"]["odd"] =
                json!({"type": "strange", "title": "Odd", "description": "Broken.", "default": 1});
        }
        if self.has("spec_local_path") {
            conn["properties"]["file_path"] = json!({"type": "string", "title": "File path", "description": "Where the file is."});
        }
        let mut spec = json!({"connectionSpecification": conn});
        if self.has("spec_no_connection_spec") {
            spec = json!({});
        }
        if !self.has("no_docs_url") {
            spec["documentationUrl"] = json!("https://docs.example.com/mock-source");
        }
        self.emit(json!({"type": "SPEC", "spec": spec.clone()}));
        if self.has("spec_twice") {
            self.emit(json!({"type": "SPEC", "spec": spec}));
        }
        ExitCode::SUCCESS
    }

    fn check(&self) -> ExitCode {
        if self.has("leak_secret") {
            self.log(&format!(
                "checking with key {}",
                self.config["api_key"].as_str().unwrap_or("")
            ));
        }
        let valid = self.config["api_key"]
            .as_str()
            .is_some_and(|k| !k.is_empty());
        let extra = self.config.as_object().is_some_and(|o| {
            o.keys().any(|k| {
                !["api_key", "pin", "auth", "records", "state_every", "faults"]
                    .contains(&k.as_str())
            })
        });
        let (status, message) = if self.has("check_fails") {
            ("FAILED", "the mock always fails")
        } else if self.has("reject_extra_config") && extra {
            ("FAILED", "unknown config field")
        } else if valid || self.has("accept_invalid") {
            ("SUCCEEDED", "")
        } else if self.has("check_crash") {
            return self.error("api_key is missing", "config_error");
        } else if self.has("vague_check_message") {
            ("FAILED", "something went wrong")
        } else if self.has("empty_check_message") {
            ("FAILED", "")
        } else {
            ("FAILED", "api_key is missing: set it to your mock API key")
        };
        let key = if self.has("snake_status") {
            "connection_status"
        } else {
            "connectionStatus"
        };
        let mut payload = json!({"status": status});
        if !message.is_empty() {
            payload["message"] = json!(message);
        }
        let mut msg = json!({"type": "CONNECTION_STATUS"});
        if !self.has("no_payload") {
            msg[key] = payload;
        }
        self.emit(msg.clone());
        if self.has("check_twice") {
            self.emit(msg);
        }
        ExitCode::SUCCESS
    }

    fn streams(&self) -> Vec<Value> {
        let mut users = json!({
            "name": "users",
            "json_schema": {"type": "object", "properties": {"id": {"type": "integer"}, "name": {"type": ["null", "string"]}}},
            "supported_sync_modes": ["full_refresh"],
            "source_defined_primary_key": [["id"]],
            "is_resumable": true,
            "source_defined_cursor": true
        });
        if self.has("not_resumable") {
            let o = users.as_object_mut().expect("object");
            o.remove("is_resumable");
            o.remove("source_defined_cursor");
        }
        if self.has("resumable_no_cursor") {
            users
                .as_object_mut()
                .map(|o| o.remove("source_defined_cursor"));
        }
        if self.has("pk_missing") {
            users["source_defined_primary_key"] = json!([["uid"]]);
        }
        if self.has("closed_schema") {
            users["json_schema"]["additionalProperties"] = json!(false);
        }
        if self.has("no_sync_modes") {
            users["supported_sync_modes"] = json!([]);
        }
        if self.has("invalid_stream_schema") {
            users["json_schema"]["type"] = json!("objekt");
        }
        let mut orders = json!({
            "name": "orders",
            "json_schema": {"type": "object", "properties": {
                "order_id": {"type": "integer", "airbyte_type": "integer"},
                "placed_on": {"type": ["null", "string"], "format": "date"}
            }},
            "supported_sync_modes": ["full_refresh", "incremental"],
            "source_defined_primary_key": [["order_id"]],
            "source_defined_cursor": true,
            "default_cursor_field": ["order_id"]
        });
        let props = &mut orders["json_schema"]["properties"];
        if self.has("bad_airbyte_type") {
            props["big"] = json!({"type": "integer", "airbyte_type": "big_integer"});
            props["at"] = json!({"type": "integer", "airbyte_type": "timestamp_with_timezone"});
            props["day"] = json!({"type": "integer", "format": "date"});
        }
        if self.has("pk_object") {
            props["meta"] = json!({"type": "object"});
            orders["source_defined_primary_key"] = json!([["meta"]]);
        }
        if self.has("allof_schema") {
            orders["json_schema"]["allOf"] = json!([{"type": "object"}]);
            orders["json_schema"]["properties"]["order_id"]["not"] = json!({"type": "string"});
        }
        if self.has("incremental_no_cursor") {
            orders
                .as_object_mut()
                .map(|o| o.remove("default_cursor_field"));
        }
        if self.has("incremental_missing_cursor_field") {
            orders["default_cursor_field"] = json!(["updated_at"]);
        }
        let notes = json!({
            "name": "notes",
            "json_schema": {"type": "object", "properties": {"text": {"type": "string"}}},
            "supported_sync_modes": ["full_refresh"],
            "is_resumable": true,
            "source_defined_cursor": true
        });
        let mut out = vec![users.clone(), orders, notes];
        if self.has("no_streams") {
            out.clear();
        }
        if self.has("dup_stream") {
            out.push(users);
        }
        out
    }

    fn discover(&self) -> ExitCode {
        if self.has("discover_fails") {
            return self.error("the mock cannot list streams", "system_error");
        }
        self.emit(json!({"type": "CATALOG", "catalog": {"streams": self.streams()}}));
        ExitCode::SUCCESS
    }

    fn read(&self, catalog: &Value, state: Option<&Value>) -> ExitCode {
        if self.has("print_plain") {
            println!("starting read");
        }
        if self.has("odd_messages") {
            println!();
            println!("{}", json!({"type": "STATE"}));
            println!(
                "{}",
                json!({"type": "TRACE", "trace": {"emitted_at": self.now()}})
            );
            println!("{}", json!({"type": "HEARTBEAT"}));
            println!(
                "{}",
                json!({"type": "STATE", "state": {"type": "GLOBAL", "global": {"stream_states": []}}})
            );
            println!(
                "{}",
                json!({"type": "STATE", "state": {"type": "STREAM", "Stream": {}}})
            );
            println!("{}", json!({"type": "STATE", "state": {"data": {}}}));
            println!("{}", json!({"type": "TRACE"}));
            println!(
                "{}",
                json!({"type": "TRACE", "trace": {"type": "STREAM_STATUS", "emitted_at": self.now()}})
            );
        }
        self.log("starting read");
        if self.has("leak_secret") {
            self.log(&format!(
                "using key {}",
                self.config["api_key"].as_str().unwrap_or("")
            ));
        }
        let configured = catalog["streams"].as_array().cloned().unwrap_or_default();
        if self.has("strict_sync_mode") {
            for c in &configured {
                let mode = c["destination_sync_mode"].as_str().unwrap_or("");
                if !["append", "overwrite", "append_dedup"].contains(&mode) {
                    return self.error(
                        &format!("Invalid catalog: unknown variant `{mode}`, expected one of `append`, `overwrite`, `append_dedup`"),
                        "config_error",
                    );
                }
            }
        }
        let states: Vec<Value> = match state {
            None => Vec::new(),
            Some(Value::Array(a)) => a.clone(),
            Some(other) => {
                if self.has("strict_state") {
                    return self.error("Invalid state: expected a list", "config_error");
                }
                let _ = other;
                Vec::new()
            }
        };
        let names: Vec<&str> = configured
            .iter()
            .filter_map(|c| c["stream"]["name"].as_str())
            .collect();
        if self.has("reject_unknown_state_stream")
            && states.iter().any(|s| {
                !names.contains(
                    &s["stream"]["stream_descriptor"]["name"]
                        .as_str()
                        .unwrap_or(""),
                )
            })
        {
            return self.error("State for an unknown stream", "config_error");
        }
        let stream_state = |name: &str| {
            states
                .iter()
                .find(|s| s["stream"]["stream_descriptor"]["name"] == name)
                .map(|s| s["stream"]["stream_state"].clone())
        };
        if self.has("next_sync_fails")
            && states
                .iter()
                .any(|s| s["stream"]["stream_state"][COMPLETE] == true)
        {
            return self.error("cannot continue after a complete sync", "system_error");
        }
        if self.has("reject_null_fields")
            && configured.iter().any(|c| {
                c.as_object()
                    .is_some_and(|o| o.values().any(Value::is_null))
            })
        {
            return self.error("Invalid catalog: null is not allowed", "config_error");
        }
        if self.has("unknown_variant_other")
            && configured.iter().any(|c| {
                c.as_object()
                    .is_some_and(|o| o.values().any(Value::is_null))
            })
        {
            return self.error(
                "Invalid catalog: unknown variant `nothing`, expected `something`",
                "config_error",
            );
        }
        if self.has("hang") {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        if self.has("leak_secret_stderr") {
            eprintln!(
                "debug: key={}",
                self.config["api_key"].as_str().unwrap_or("")
            );
        }
        if self.has("fail_read") || self.has("fail_without_trace") {
            return self.error("the mock read fails", "system_error");
        }
        if self.has("record_unknown_stream") {
            self.record("ghost", json!({"id": 1}));
        }
        for name in names {
            match name {
                "users" => self.read_users(stream_state("users")),
                "orders" => self.read_orders(),
                "notes" => self.read_notes(stream_state("notes")),
                _ => {}
            }
        }
        if self.has("error_but_success") {
            self.emit(json!({"type": "TRACE", "trace": {
                "type": "ERROR", "emitted_at": self.now(),
                "error": {"message": "something failed", "failure_type": "system_error"}
            }}));
        }
        ExitCode::SUCCESS
    }

    fn record(&self, stream: &str, data: Value) {
        let mut record = json!({"stream": stream, "data": data, "emitted_at": self.now()});
        if self.has("extra_record_field") {
            record["extra"] = json!(1);
        }
        self.emit(json!({"type": "RECORD", "record": record}));
    }

    /// Resumable without a primary key: three notes, a checkpoint after each.
    fn read_notes(&self, state: Option<Value>) {
        let start = match &state {
            Some(s) if s[COMPLETE] != true => s["offset"].as_u64().unwrap_or(0),
            _ => 0,
        };
        self.status("notes", "STARTED");
        self.status("notes", "RUNNING");
        let mut since = 0;
        for n in start..3 {
            self.record(
                "notes",
                json!({"text": format!("synthetic note {}", n + 1)}),
            );
            since += 1;
            if n + 1 < 3 && !self.has("no_final_state") {
                self.state("notes", json!({"offset": n + 1}), since);
                since = 0;
            }
        }
        if !self.has("no_final_state") {
            self.state("notes", json!({COMPLETE: true}), since);
        }
        self.status("notes", "COMPLETE");
    }

    fn read_users(&self, state: Option<Value>) {
        let total = self.config["records"].as_u64().unwrap_or(6);
        let every = self.config["state_every"].as_u64().unwrap_or(2).max(1);
        let mut start = match &state {
            Some(s) if s[COMPLETE] == true => 0,
            Some(s) => s["offset"].as_u64().unwrap_or(0),
            None => 0,
        };
        if self.has("bad_resume") && start > 0 {
            start += 1;
        }
        let salt = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0);
        if !self.has("late_started") {
            self.status("users", "STARTED");
        }
        let mut since = 0;
        let mut running = false;
        for n in start..total {
            if !running {
                self.status("users", "RUNNING");
                running = true;
            }
            let id = if self.has("unstable_pk") {
                json!(n * 1_000_000_000 + salt)
            } else {
                json!(n + 1)
            };
            let id = if self.has("wrong_type") {
                json!(id.to_string())
            } else {
                id
            };
            let id = if self.has("null_pk") && n == start {
                Value::Null
            } else {
                id
            };
            let id = if self.has("dup_pk") { json!(1) } else { id };
            self.record(
                "users",
                json!({"id": id, "name": format!("User {}", n + 1)}),
            );
            if self.has("late_started") && n == start {
                self.status("users", "STARTED");
            }
            since += 1;
            if (n + 1) % every == 0 && n + 1 < total && !self.has("no_final_state") {
                self.state("users", json!({"offset": n + 1}), since);
                since = 0;
            }
        }
        if !self.has("no_final_state") {
            let last = if self.has("ignore_completion") {
                json!({"offset": total})
            } else {
                json!({COMPLETE: true})
            };
            self.state("users", last, since);
        }
        if !self.has("no_complete") {
            self.status("users", "COMPLETE");
        }
    }

    fn read_orders(&self) {
        self.status("orders", "STARTED");
        self.status("orders", "RUNNING");
        let count = if self.has("empty_orders") { 0 } else { 3 };
        for n in 1..=count {
            self.record(
                "orders",
                json!({"order_id": n, "placed_on": format!("2024-01-0{n}")}),
            );
        }
        if !self.has("no_final_state") {
            self.state("orders", json!({}), 3);
        }
        self.status("orders", "COMPLETE");
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn load(path: Option<String>) -> Option<Value> {
    let text = std::fs::read_to_string(path?).ok()?;
    serde_json::from_str(&text).ok()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let config = load(arg(&args, "--config")).unwrap_or(json!({}));
    let faults = config["faults"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f.as_str().map(String::from))
        .collect();
    // `spec` has no config, so faults for it come from the environment.
    let mut faults: HashSet<String> = faults;
    if let Ok(env) = std::env::var("MOCK_SOURCE_FAULTS") {
        faults.extend(
            env.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        );
    }
    let mock = Mock { faults, config };
    match args.get(1).map(String::as_str) {
        Some("spec") => mock.spec(),
        Some("check") => mock.check(),
        Some("discover") => mock.discover(),
        Some("read") => {
            let catalog = load(arg(&args, "--catalog")).unwrap_or(json!({"streams": []}));
            let state = load(arg(&args, "--state"));
            mock.read(&catalog, state.as_ref())
        }
        _ => {
            eprintln!("usage: mock-source spec|check|discover|read");
            ExitCode::from(2)
        }
    }
}

//! D rules: the discovered catalog, mirroring the catalog checks of Airbyte's standard tests.

use std::collections::BTreeSet;

use serde_json::Value;

use super::schema::possible_types;
use super::support::skipped;
use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::finding::Finding;

const AIRBYTE_TYPES: &[(&str, &[&str])] = &[
    ("timestamp_with_timezone", &["string"]),
    ("timestamp_without_timezone", &["string"]),
    ("time_with_timezone", &["string"]),
    ("time_without_timezone", &["string"]),
    ("integer", &["integer", "number"]),
];

const RULES: &[RuleDoc] = &[
    rule!("D001", Discover, Manual, "discover emits one CATALOG message and exits 0",
        "The platform reads the catalog to build the stream selection."),
    rule!("D002", Discover, Manual, "The catalog has streams with unique names",
        "Stream names identify tables and state. Duplicates overwrite each other."),
    rule!("D003", Discover, Manual, "Stream schemas are valid JSON Schema objects",
        "Destinations create tables from the stream schema."),
    rule!("D004", Discover, Manual, "Streams declare their sync modes",
        "The UI offers only the declared sync modes."),
    rule!("D005", Discover, Manual, "Primary keys exist in the schema and are scalar",
        "Destinations deduplicate on the primary key. A missing or nested key breaks dedup."),
    rule!("D006", Discover, Manual, "Schemas avoid allOf, not and additionalProperties: false",
        "Destinations do not support allOf and not, and a closed schema turns a removed field into a breaking change."),
    rule!("D007", Discover, Manual, "Resumable and incremental streams declare their cursor",
        "The protocol requires source_defined_cursor when is_resumable is set, and incremental streams need a cursor field that exists."),
    rule!("D008", Discover, Manual, "Types and formats are in the Airbyte type system",
        "Destinations map airbyte_type and temporal formats to column types. Unknown ones become strings or fail."),
];

pub struct DiscoverCheck;

impl Check for DiscoverCheck {
    fn layer(&self) -> Layer {
        Layer::Discover
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        run(ctx)
    }
}

fn run(ctx: &Context) -> Vec<Finding> {
    let Some(run) = ctx.discover_run() else {
        return vec![skipped("D001", &ctx.missing_config_reason())];
    };
    let mut out = Vec::new();
    let catalogs = run.of_type("CATALOG");
    if catalogs.len() != 1 || !run.success() {
        out.push(
            Finding::error(
                "D001",
                format!(
                    "discover emitted {} CATALOG messages ({})",
                    catalogs.len(),
                    run.outcome()
                ),
            )
            .key("count")
            .evidence(crate::finding::truncate(&run.stdout, 400))
            .manual("Make discover emit exactly one CATALOG message and exit 0."),
        );
    }
    let streams = ctx.streams();
    if catalogs.len() == 1 && streams.is_empty() {
        out.push(
            Finding::error("D002", "The catalog has no streams")
                .key("empty")
                .manual("Discover at least one stream for a valid config."),
        );
    }
    let mut names = BTreeSet::new();
    for s in &streams {
        let name = s["name"].as_str().unwrap_or("?");
        if !names.insert(name) {
            out.push(
                Finding::error("D002", format!("Stream `{name}` appears more than once"))
                    .key(format!("dup:{name}"))
                    .manual("Give every stream a unique name, or use namespaces."),
            );
        }
        out.extend(check_stream(name, s));
    }
    out
}

fn field<'a>(schema: &'a Value, path: &[String]) -> Option<&'a Value> {
    let mut node = schema;
    for part in path {
        node = node.get("properties")?.get(part)?;
    }
    Some(node)
}

/// Every subschema with its JSON pointer.
fn subschemas<'a>(node: &'a Value, pointer: String, out: &mut Vec<(String, &'a Value)>) {
    if !node.is_object() {
        return;
    }
    out.push((pointer.clone(), node));
    for key in ["properties", "patternProperties", "definitions", "$defs"] {
        if let Some(m) = node[key].as_object() {
            for (k, v) in m {
                subschemas(v, format!("{pointer}/{key}/{k}"), out);
            }
        }
    }
    for key in ["allOf", "anyOf", "oneOf", "prefixItems"] {
        for (i, v) in node[key].as_array().into_iter().flatten().enumerate() {
            subschemas(v, format!("{pointer}/{key}/{i}"), out);
        }
    }
    for key in [
        "items",
        "additionalProperties",
        "not",
        "if",
        "then",
        "else",
        "contains",
    ] {
        match &node[key] {
            Value::Object(_) => subschemas(&node[key], format!("{pointer}/{key}"), out),
            Value::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    subschemas(v, format!("{pointer}/{key}/{i}"), out);
                }
            }
            _ => {}
        }
    }
}

/// The problems of one discovered stream: its schema, sync modes, primary key and cursor.
pub fn check_stream(name: &str, s: &Value) -> Vec<Finding> {
    let schema = &s["json_schema"];
    let mut out = schema_validity(name, schema);
    out.extend(sync_modes(name, s));
    out.extend(primary_keys(name, s, schema));
    let mut subs = Vec::new();
    subschemas(schema, String::new(), &mut subs);
    for (pointer, sub) in &subs {
        out.extend(unsupported_keywords(name, pointer, sub));
        out.extend(type_system(name, pointer, sub));
    }
    out.extend(cursors(name, s, schema));
    out
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str().map(String::from))
        .collect()
}

/// D003
fn schema_validity(name: &str, schema: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Err(e) = jsonschema::draft7::meta::validate(schema) {
        out.push(
            Finding::error(
                "D003",
                format!("The schema of `{name}` is not valid JSON Schema"),
            )
            .key(format!("{name}:invalid"))
            .evidence(e.to_string())
            .manual("Fix the stream schema so it validates against JSON Schema draft 7."),
        );
    }
    if !possible_types(schema).contains("object") {
        out.push(
            Finding::error("D003", format!("The schema of `{name}` is not an object"))
                .key(format!("{name}:type"))
                .manual("Give the stream schema \"type\": \"object\" at the top."),
        );
    }
    out
}

/// D004
fn sync_modes(name: &str, s: &Value) -> Option<Finding> {
    strings(&s["supported_sync_modes"]).is_empty().then(|| {
        Finding::error("D004", format!("`{name}` declares no sync modes"))
            .key(name.to_string())
            .manual("Set supported_sync_modes, at least [\"full_refresh\"].")
    })
}

/// D005
fn primary_keys(name: &str, s: &Value, schema: &Value) -> Vec<Finding> {
    let paths = s["source_defined_primary_key"]
        .as_array()
        .into_iter()
        .flatten()
        .map(strings);
    paths
        .filter_map(|parts| {
            let label = parts.join(".");
            if parts.is_empty() {
                return Some(
                    Finding::error(
                        "D005",
                        format!("`{name}` declares a primary key with an empty path"),
                    )
                    .key(format!("{name}:empty-key"))
                    .manual(
                        "Every primary key path needs at least one field name, like [[\"id\"]].",
                    ),
                );
            }
            let Some(f) = field(schema, &parts) else {
                return Some(
                    Finding::error(
                        "D005",
                        format!("Primary key `{label}` of `{name}` is not in its schema"),
                    )
                    .key(format!("{name}:{label}"))
                    .manual("Add the key field to the stream schema or fix the key path."),
                );
            };
            let types = possible_types(f);
            (types.contains("object") || types.contains("array")).then(|| {
                Finding::error(
                    "D005",
                    format!("Primary key `{label}` of `{name}` is an object or array"),
                )
                .key(format!("{name}:{label}:scalar"))
                .manual("Use scalar fields as primary key.")
            })
        })
        .collect()
}

/// D006
fn unsupported_keywords(name: &str, pointer: &str, sub: &Value) -> Vec<Finding> {
    let mut out: Vec<Finding> = ["allOf", "not"]
        .into_iter()
        .filter(|k| sub.get(k).is_some())
        .map(|keyword| {
            Finding::error(
                "D006",
                format!("The schema of `{name}` uses `{keyword}` at {pointer}"),
            )
            .key(format!("{name}:{keyword}:{pointer}"))
            .manual("Rewrite the schema without allOf and not; destinations do not support them.")
        })
        .collect();
    if sub.get("additionalProperties") == Some(&Value::Bool(false)) {
        out.push(
            Finding::error(
                "D006",
                format!("The schema of `{name}` sets additionalProperties: false at {pointer}"),
            )
            .key(format!("{name}:closed:{pointer}"))
            .manual("Remove additionalProperties: false."),
        );
    }
    out
}

/// D008: `airbyte_type` values and temporal formats.
fn type_system(name: &str, pointer: &str, sub: &Value) -> Vec<Finding> {
    let json_types = possible_types(sub);
    let mut out = Vec::new();
    if let Some(at) = sub.get("airbyte_type") {
        match at
            .as_str()
            .and_then(|a| AIRBYTE_TYPES.iter().find(|(n, _)| *n == a))
        {
            None => out.push(
                Finding::error(
                    "D008",
                    format!("`{name}` uses unknown airbyte_type {at} at {pointer}"),
                )
                .key(format!("{name}:at:{pointer}"))
                .manual("Use an airbyte_type of the Airbyte type system or remove it."),
            ),
            Some((_, ok))
                if !json_types.is_empty() && !ok.iter().any(|t| json_types.contains(*t)) =>
            {
                out.push(
                    Finding::error(
                        "D008",
                        format!("`{name}` puts airbyte_type {at} on {json_types:?} at {pointer}"),
                    )
                    .key(format!("{name}:at:{pointer}"))
                    .manual(format!("airbyte_type {at} needs one of {ok:?}.")),
                )
            }
            Some(_) => {}
        }
    }
    let temporal = sub
        .get("format")
        .and_then(Value::as_str)
        .filter(|f| ["date", "date-time", "time"].contains(f));
    if let Some(fmt) = temporal.filter(|_| !json_types.is_empty() && !json_types.contains("string"))
    {
        out.push(
            Finding::error(
                "D008",
                format!("`{name}` uses format {fmt} on a non-string at {pointer}"),
            )
            .key(format!("{name}:fmt:{pointer}"))
            .manual("Temporal formats only apply to strings."),
        );
    }
    out
}

/// D007
fn cursors(name: &str, s: &Value, schema: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    if s["is_resumable"] == true && s.get("source_defined_cursor").is_none_or(Value::is_null) {
        out.push(
            Finding::error("D007", format!("`{name}` is resumable but does not set source_defined_cursor"))
                .key(format!("{name}:resumable"))
                .manual("The protocol requires source_defined_cursor when is_resumable is true; set it to true."),
        );
    }
    if !strings(&s["supported_sync_modes"])
        .iter()
        .any(|m| m == "incremental")
    {
        return out;
    }
    let cursor = strings(&s["default_cursor_field"]);
    if s["source_defined_cursor"] == true && cursor.is_empty() {
        out.push(
            Finding::error("D007", format!("`{name}` is incremental with a source-defined cursor but no default_cursor_field"))
                .key(format!("{name}:cursor"))
                .manual("Set default_cursor_field to the cursor path."),
        );
    } else if !cursor.is_empty() && field(schema, &cursor).is_none() {
        out.push(
            Finding::error(
                "D007",
                format!(
                    "Cursor `{}` of `{name}` is not in its schema",
                    cursor.join(".")
                ),
            )
            .key(format!("{name}:cursor-missing"))
            .manual("Add the cursor field to the schema or fix default_cursor_field."),
        );
    }
    out
}

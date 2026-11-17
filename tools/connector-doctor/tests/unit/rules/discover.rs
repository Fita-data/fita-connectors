use connector_doctor::rules::discover::check_stream;
use serde_json::{json, Value};

fn problems(stream: Value) -> Vec<String> {
    check_stream("s", &stream)
        .into_iter()
        .map(|f| format!("{} {}", f.rule, f.title))
        .collect()
}

#[test]
fn walks_every_kind_of_subschema() {
    let p = problems(json!({
        "supported_sync_modes": ["full_refresh"],
        "json_schema": {
            "type": "object",
            "properties": {"a": {"anyOf": [{"type": "string"}, {"type": "null"}]}, "flag": true},
            "patternProperties": {"^x": {"not": {}}},
            "definitions": {"d": {"type": "object", "additionalProperties": false}},
            "items": [{"allOf": []}],
            "additionalProperties": {"type": "string"}
        }
    }));
    assert!(
        p.iter()
            .any(|x| x.contains("`not` at /patternProperties/^x")),
        "{p:?}"
    );
    assert!(
        p.iter()
            .any(|x| x.contains("additionalProperties: false at /definitions/d")),
        "{p:?}"
    );
    assert!(p.iter().any(|x| x.contains("`allOf` at /items/0")), "{p:?}");
}

#[test]
fn primary_keys() {
    let p = problems(json!({
        "supported_sync_modes": ["full_refresh"],
        "source_defined_primary_key": [["k"], [], ["missing"]],
        "json_schema": {"type": "object", "properties": {"k": {"anyOf": [{"type": "object"}]}}}
    }));
    assert_eq!(
        p,
        [
            "D005 Primary key `k` of `s` is an object or array",
            "D005 `s` declares a primary key with an empty path",
            "D005 Primary key `missing` of `s` is not in its schema",
        ]
    );
}

#[test]
fn schemas_modes_types_and_cursors() {
    let p = problems(json!({
        "supported_sync_modes": [],
        "is_resumable": true,
        "json_schema": {"type": "objekt"}
    }));
    for want in [
        "D003 The schema of `s` is not valid JSON Schema",
        "D003 The schema of `s` is not an object",
        "D004",
        "D007 `s` is resumable",
    ] {
        assert!(p.iter().any(|x| x.starts_with(want)), "{want}: {p:?}");
    }
    let p = problems(json!({
        "supported_sync_modes": ["incremental"],
        "source_defined_cursor": true,
        "json_schema": {"type": "object", "properties": {
            "a": {"type": "integer", "airbyte_type": "big_integer"},
            "b": {"type": "integer", "airbyte_type": "timestamp_with_timezone"},
            "c": {"type": "integer", "format": "date"},
            "d": {"type": "integer", "airbyte_type": "integer"},
            "e": {"type": "string", "format": "date"}
        }}
    }));
    assert_eq!(
        p.iter().filter(|x| x.starts_with("D008")).count(),
        3,
        "{p:?}"
    );
    assert!(
        p.iter().any(|x| x.contains("no default_cursor_field")),
        "{p:?}"
    );
    let p = problems(json!({
        "supported_sync_modes": ["incremental"],
        "default_cursor_field": ["updated_at"],
        "json_schema": {"type": "object"}
    }));
    assert_eq!(p, ["D007 Cursor `updated_at` of `s` is not in its schema"]);
}

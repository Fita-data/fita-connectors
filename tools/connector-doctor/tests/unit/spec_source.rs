use std::path::PathBuf;

use connector_doctor::rust::source::SourceFile;
use connector_doctor::rust::text_edit::apply_edits;
use connector_doctor::spec_source::json_macro::{json_macros, JNode};
use connector_doctor::spec_source::{locate, set, SpecLocator};
use serde_json::{json, Value};

use crate::support::workspace_with;

const SPEC_RS: &str = r#"pub fn connection_specification() -> Value {
    json!({
        "title": "Demo",
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "title": "Path"
            },
            "api_token": {"type": "string"},
            "empty": {}
        }
    })
}
"#;

fn root() -> (SourceFile, JNode) {
    let file = SourceFile::new("spec.rs".into(), SPEC_RS.into());
    let root = json_macros(&file).remove(0);
    (file, root)
}

fn set_in_macro(pointer: &str, key: &str, value: Value) -> String {
    let (file, root) = root();
    let edit = root
        .get(pointer)
        .unwrap()
        .set_edit(&file, key, &value)
        .unwrap();
    apply_edits(SPEC_RS, vec![edit]).unwrap()
}

#[test]
fn parses_json_macros_with_positions() {
    let (_, root) = root();
    assert_eq!(root.to_value()["properties"]["path"]["title"], "Path");
    assert_eq!(
        root.get("/properties/path").map(|n| n.start().line),
        Some(6)
    );
    assert!(
        root.get("/properties/path/title/0").is_none(),
        "cannot index into a literal"
    );
}

#[test]
fn inserts_keys_in_multiline_inline_and_empty_objects() {
    let a = set_in_macro("/properties/path", "airbyte_secret", json!(true));
    assert!(a.contains("\"path\": {\n                \"airbyte_secret\": true,\n                \"type\": \"string\""), "{a}");
    let b = set_in_macro("/properties/api_token", "airbyte_secret", json!(true));
    assert!(
        b.contains(r#""api_token": {"airbyte_secret": true, "type": "string"}"#),
        "{b}"
    );
    let c = set_in_macro("/properties/empty", "title", json!("Empty"));
    assert!(c.contains(r#""empty": {"title": "Empty"}"#), "{c}");
    let d = set_in_macro("/properties/path", "title", json!("File path"));
    assert!(d.contains(r#""title": "File path""#), "{d}");
    for out in [a, b, c, d] {
        syn::parse_file(&out).unwrap();
    }
    let (file, root) = root();
    assert!(
        root.get("/title")
            .unwrap()
            .set_edit(&file, "k", &json!(1))
            .is_none(),
        "only objects"
    );
}

#[test]
fn literal_values() {
    let file = SourceFile::new(
        "s.rs".into(),
        "json!({\"n\": 1.5, \"b\": true, \"neg\": -2, \"e\": some_call(), \"s\": \"t\", \"p\": (1)})".into(),
    );
    let v = json_macros(&file).remove(0).to_value();
    assert_eq!(
        v,
        json!({"n": 1.5, "b": true, "neg": -2, "e": null, "s": "t", "p": null})
    );
    assert!(json_macros(&SourceFile::new("b.rs".into(), "\"open".into())).is_empty());
}

#[test]
fn specs_in_json_files() {
    let spec = json!({"properties": {"a": {"type": "string"}}, "oneOf": [{"title": "x"}]});
    let (_d, p) = workspace_with(&[("spec.json", &spec.to_string())]);
    let loc = locate(&p, &spec, "/properties/a").unwrap();
    assert_eq!((loc.file, loc.line), (PathBuf::from("c/spec.json"), None));
    let edit = set(&p, &spec, "/properties/a", "title", &json!("A")).unwrap();
    assert!(edit.after.contains("\"title\": \"A\""), "{}", edit.after);
    assert!(set(&p, &spec, "/nope", "title", &Value::Null)
        .unwrap_err()
        .contains("is not an object"));
}

#[test]
fn picks_the_json_block_of_the_emitted_spec() {
    let code = r#"fn other() -> Value { json!({"title": "Other", "properties": {"a": {}}}) }
fn spec() -> Value {
    json!({"title": "Demo", "properties": {"a": {"type": "string", "enum": ["x", "y"]}, "b": [1, 2]}, "oneOf": [{"title": "first"}]})
}
fn not_json() { let key = "k"; json!({ key: 1 }); json!({"a" => 1}); json!(value); }
"#;
    let (_d, p) = workspace_with(&[("src/spec.rs", code), ("spec.json", "{\"properties\": {}}")]);
    std::fs::write(p.dir.join("src/binary.rs"), [0xff_u8, 0xfe]).unwrap();
    let spec = json!({"title": "Demo", "properties": {"a": {"type": "string"}, "b": [1, 2]}});
    let locator = SpecLocator::new(&p, &spec);
    assert_eq!(
        locator.at("/properties/a").unwrap().line,
        Some(3),
        "the block with the same title wins"
    );
    assert_eq!(locator.at("/properties/b").unwrap().line, Some(3));
    assert_eq!(locator.at("/oneOf/0").unwrap().line, Some(3));
    let edit = set(&p, &spec, "/properties", "a", &json!("text")).unwrap();
    assert!(
        edit.after.contains("\"a\": \"text\", \"b\""),
        "replaces an object value: {}",
        edit.after
    );
    let edit = set(&p, &spec, "/properties", "b", &json!(3)).unwrap();
    assert!(
        edit.after.contains("\"b\": 3}"),
        "replaces an array value: {}",
        edit.after
    );
    assert!(set(&p, &spec, "/title", "x", &Value::Null)
        .unwrap_err()
        .contains("is not an object"));
    assert!(set(&p, &spec, "/missing", "x", &Value::Null)
        .unwrap_err()
        .contains("is not in the json! block"));
    assert!(locate(&p, &json!({"title": "no properties"}), "").is_none());
    let other = json!({"properties": {"zzz": {}}});
    assert!(locate(&p, &other, "").is_none());
    assert!(set(&p, &other, "", "x", &Value::Null)
        .unwrap_err()
        .contains("Cannot find where the spec is written"));
}

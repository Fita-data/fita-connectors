use std::path::PathBuf;

use connector_doctor::fix::fixers::rename_key;

use crate::support::temp_file;

const MESSAGE: &str = r##"use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Message {
    Spec { spec: Value },
    ConnectionStatus { connection_status: Status },
}

#[cfg(test)]
mod tests {
    #[test]
    fn shape() {
        let v = json!({"type": "CONNECTION_STATUS", "connection_status": {"status": "FAILED"}});
        assert_eq!(v["connection_status"], 1);
        let raw = r#"{"connection_status":{}}"#;
    }
}
"##;

#[test]
fn renames_the_field_and_the_test_literals() {
    let (_d, p) = temp_file("lib.rs", MESSAGE);
    let edits = rename_key(
        std::slice::from_ref(&p),
        "connection_status",
        "connectionStatus",
    )
    .unwrap();
    assert_eq!(edits.len(), 1);
    let after = &edits[0].after;
    assert!(after.contains("ConnectionStatus { #[serde(rename = \"connectionStatus\")]\n    connection_status: Status }"), "{after}");
    assert!(
        after.contains(r#""connectionStatus": {"status""#),
        "{after}"
    );
    assert!(after.contains(r#"v["connectionStatus"]"#), "{after}");
    assert!(
        after.contains(r##"r#"{"connectionStatus":{}}"#"##),
        "{after}"
    );
    syn::parse_file(after).unwrap();
}

#[test]
fn replaces_an_existing_rename_and_handles_pub_crate() {
    let text = "pub struct S {\n    #[serde(rename = \"old\")]\n    pub(crate) value: u8,\n    pub(crate) other_name: u8,\n}\n";
    let (_d, p) = temp_file("lib.rs", text);
    let after = &rename_key(std::slice::from_ref(&p), "old", "new").unwrap()[0].after;
    assert!(after.contains("#[serde(rename = \"new\")]"), "{after}");
    let after = &rename_key(std::slice::from_ref(&p), "other_name", "otherName").unwrap()[0].after;
    let want = "#[serde(rename = \"otherName\")]\n    pub(crate) other_name";
    assert!(after.contains(want), "{after}");
}

#[test]
fn test_files_are_updated_too() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib.rs");
    std::fs::write(&lib, "struct S { bad_key: u8 }\n").unwrap();
    std::fs::create_dir_all(dir.path().join("tests")).unwrap();
    let t = dir.path().join("tests/it.rs");
    std::fs::write(&t, "const K: &str = \"bad_key\";\n").unwrap();
    let edits = rename_key(&[lib, t], "bad_key", "goodKey").unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[1].after, "const K: &str = \"goodKey\";\n");
}

#[test]
fn refuses_ambiguous_or_missing_fields() {
    let (_d, p) = temp_file("lib.rs", "struct A { x_y: u8 }\nstruct B { x_y: u8 }\n");
    let e = rename_key(std::slice::from_ref(&p), "x_y", "xY").unwrap_err();
    assert!(e.contains("Several Rust fields serialize to `x_y`"), "{e}");
    let e = rename_key(std::slice::from_ref(&p), "nothing", "x").unwrap_err();
    assert!(e.contains("No Rust field"), "{e}");
    let e = rename_key(&[PathBuf::from("/no/such/file.rs")], "a", "b").unwrap_err();
    assert!(e.contains("Skipped files: Cannot read"), "{e}");
}

use connector_doctor::rust::source::SourceFile;
use connector_doctor::rust::test_code::{rename_json_key, test_ranges};
use connector_doctor::rust::text_edit::apply_edits;

const LIB: &str = r##"struct S { bad_key: u8 }
mod helpers {
    #[cfg(test)]
    mod t {
        const A: &str = "bad_key";
        const B: &str = "{\"bad_key\": 1}";
        const C: &str = r#"{"bad_key": 2}"#;
        const D: u8 = 1;
    }
}
const OUTSIDE: &str = "bad_key";
"##;

#[test]
fn renames_the_key_only_inside_test_code() {
    let file = SourceFile::new("lib.rs".into(), LIB.into());
    let ast = file.parse().unwrap();
    assert_eq!(test_ranges(&file, &ast).len(), 1);
    let edits = rename_json_key(&file, &ast, "bad_key", "goodKey").unwrap();
    let after = apply_edits(&file.text, edits).unwrap();
    assert!(after.contains(r#"const A: &str = "goodKey";"#), "{after}");
    assert!(after.contains(r#""{\"goodKey\": 1}""#), "{after}");
    assert!(after.contains(r##"r#"{"goodKey": 2}"#"##), "{after}");
    assert!(
        after.contains(r#"const OUTSIDE: &str = "bad_key";"#),
        "{after}"
    );
}

#[test]
fn whole_files_under_tests_are_test_code() {
    let file = SourceFile::new(
        "c/tests/it.rs".into(),
        "const K: &str = \"bad_key\";\n".into(),
    );
    let ast = file.parse().unwrap();
    assert_eq!(test_ranges(&file, &ast), [(0, file.text.len())]);
    let edits = rename_json_key(&file, &ast, "bad_key", "goodKey").unwrap();
    assert_eq!(
        apply_edits(&file.text, edits).unwrap(),
        "const K: &str = \"goodKey\";\n"
    );
}

#[test]
fn files_without_tests_need_no_edits() {
    let file = SourceFile::new(
        "lib.rs".into(),
        "mod other;\nconst K: &str = \"bad_key\";\n".into(),
    );
    let ast = file.parse().unwrap();
    assert!(rename_json_key(&file, &ast, "bad_key", "x")
        .unwrap()
        .is_empty());
}

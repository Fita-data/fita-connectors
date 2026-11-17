use connector_doctor::rust::source::{ParsedFiles, SourceFile};
use connector_doctor::rust::text_edit::{apply_edits, TextEdit};
use proc_macro2::LineColumn;

use crate::support::temp_file;

#[test]
fn offsets_lines_and_indents() {
    let file = SourceFile::new("lib.rs".into(), "fn a() {}\n    let é = 1;\n".into());
    assert_eq!(
        file.offset(LineColumn { line: 2, column: 8 }),
        18,
        "columns count characters"
    );
    assert_eq!(
        file.offset(LineColumn {
            line: 999,
            column: 0
        }),
        file.text.len()
    );
    assert_eq!(file.line_start(999), file.text.len());
    assert_eq!(file.indent_of_line(2), "    ");
    assert!(!file.is_test_file());
    assert!(SourceFile::new("c/tests/it.rs".into(), String::new()).is_test_file());
}

#[test]
fn unreadable_unparsable_and_untokenizable_files() {
    assert!(SourceFile::read(std::path::Path::new("/no/such.rs")).is_err());
    assert!(SourceFile::new("x.rs".into(), "fn (".into())
        .parse()
        .is_err());
    assert!(SourceFile::new("x.rs".into(), "\"unterminated".into())
        .tokens()
        .is_err());
    let (_d, bad) = temp_file("bad.rs", "fn (");
    let (_e, good) = temp_file("good.rs", "fn a() {}");
    let parsed = ParsedFiles::load(&[bad, good, "/no/such.rs".into()]);
    assert_eq!(parsed.files.len(), 1);
    assert_eq!(parsed.skipped.len(), 2);
    assert!(parsed
        .skipped_note()
        .starts_with(". Skipped files: Cannot parse"));
    assert_eq!(ParsedFiles::load(&[]).skipped_note(), "");
}

#[test]
fn edits_apply_from_the_end_and_never_overlap() {
    let ok = vec![TextEdit::replace(0, 1, "A"), TextEdit::insert(5, "-")];
    assert_eq!(apply_edits("0123456789", ok).unwrap(), "A1234-56789");
    let overlapping = vec![TextEdit::replace(0, 4, "a"), TextEdit::replace(2, 6, "b")];
    assert!(apply_edits("0123456789", overlapping)
        .unwrap_err()
        .contains("overlap"));
}

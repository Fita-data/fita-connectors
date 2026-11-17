use connector_doctor::file_edit::FileEdit;

use crate::support::workspace_with;

#[test]
fn diffs_and_changes() {
    let (_d, p) = workspace_with(&[("notes.md", "a\n")]);
    let changed = FileEdit::replacing(p.dir.join("notes.md"), "b\n".into());
    assert!(changed.changes_something());
    let diff = changed.diff(&p);
    assert!(
        diff.contains("--- a/c/notes.md") && diff.contains("-a") && diff.contains("+b"),
        "{diff}"
    );
    let created = FileEdit::replacing(p.dir.join("new.md"), "x\n".into());
    assert!(created.before.is_none());
    assert!(created.diff(&p).contains("--- /dev/null"));
    assert!(!FileEdit::replacing(p.dir.join("notes.md"), "a\n".into()).changes_something());
}

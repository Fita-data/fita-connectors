//! Helpers shared by the integration tests.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A fresh copy of tests/fixtures/broken-workspace, and the path of its connector.
pub fn copy_workspace() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken-workspace");
    copy_dir(&fixture, dir.path());
    let connector = dir.path().join("connectors/source-demo");
    (dir, connector)
}

/// Builds of the fixture copies share one target directory, so dependencies compile once.
/// Every test sets the same value, so concurrent calls agree.
pub fn target_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fixture-target")
}

pub fn set_target_dir() {
    std::env::set_var("CARGO_TARGET_DIR", target_dir());
}

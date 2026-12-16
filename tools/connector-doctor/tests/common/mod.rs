//! Helpers shared by the integration tests.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
            // On macOS the copy keeps the fixture's old mtime, and cargo would take a binary
            // built from another copy as fresh. A new mtime makes cargo build this one.
            std::fs::File::options()
                .write(true)
                .open(&target)
                .unwrap()
                .set_modified(std::time::SystemTime::now())
                .unwrap();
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

/// Held for the whole of a test that builds a fixture copy. The copies share [`target_dir`],
/// where cargo leaves each connector binary at the same path, so without it one test can
/// replace the binary another test is running: `check` then runs a connector that `fix`
/// already repaired in another copy.
pub fn fixture_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

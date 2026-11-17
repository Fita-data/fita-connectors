//! Helpers for unit tests.

use std::path::{Path, PathBuf};

use connector_doctor::project::Project;

/// A file with `text` in a fresh directory.
pub fn temp_file(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    write(&path, text);
    (dir, path)
}

pub fn write(path: &Path, text: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A workspace with one crate `c` and the given files inside the crate.
pub fn workspace_with(files: &[(&str, &str)]) -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"c\"]\n",
    );
    write(
        &dir.path().join("c/Cargo.toml"),
        "[package]\nname = \"c\"\nversion = \"0.1.0\"\n",
    );
    std::fs::create_dir_all(dir.path().join("c/src")).unwrap();
    for (name, text) in files {
        write(&dir.path().join("c").join(name), text);
    }
    let project = Project::load(&dir.path().join("c")).unwrap();
    (dir, project)
}

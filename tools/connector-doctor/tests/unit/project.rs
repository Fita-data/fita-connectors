use std::path::{Path, PathBuf};

use connector_doctor::project::{find_workspace_root, read_toml, toml_get, Project};

use crate::support::write;

#[test]
fn reads_package_version_binary_and_path_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("Cargo.toml"), "[workspace]\nmembers = [\"c\", \"lib\", \"util\"]\n[workspace.package]\nversion = \"1.2.3\"\n[workspace.dependencies]\nlib = { path = \"lib\" }\nserde = \"1\"\n");
    write(&root.join("c/Cargo.toml"), "[package]\nname = \"c\"\nversion.workspace = true\n[[bin]]\nname = \"c-bin\"\npath = \"src/main.rs\"\n[dependencies]\nlib.workspace = true\nserde.workspace = true\nregex = \"1\"\nutil = { path = \"../util\" }\n[dev-dependencies]\nutil = { path = \"../util\" }\n");
    write(&root.join("c/src/main.rs"), "fn main() {}\n");
    write(&root.join("c/src/nested/deep.rs"), "");
    write(&root.join("c/tests/t.rs"), "");
    write(&root.join("c/examples/e.rs"), "");
    write(&root.join("lib/Cargo.toml"), "[package]\nname = \"lib\"\n");
    write(&root.join("lib/src/lib.rs"), "");
    write(
        &root.join("util/Cargo.toml"),
        "[package]\nname = \"util\"\n",
    );
    let p = Project::load(&root.join("c")).unwrap();
    assert_eq!(
        (p.package.as_str(), p.version.as_str(), p.binary.as_str()),
        ("c", "1.2.3", "c-bin")
    );
    assert_eq!(p.rel_dir, "c");
    assert_eq!(p.path_deps.len(), 2, "{:?}", p.path_deps);
    assert_eq!(p.crate_dirs().len(), 3);
    assert_eq!(p.rust_files().len(), 5);
    assert_eq!(
        p.connector_rust_files().len(),
        2,
        "sub-folders of src count"
    );
    assert!(p.report_dir().ends_with("doctor/c"));
    assert_eq!(
        Project::package_of(&p.dir.join("src/main.rs")).as_deref(),
        Some("c")
    );
    assert_eq!(
        Project::package_of(&root.join("Cargo.toml")),
        None,
        "the workspace root is no package"
    );
    assert_eq!(
        p.relative(Path::new("/elsewhere/x")),
        PathBuf::from("/elsewhere/x")
    );
}

#[test]
fn errors() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(Project::load(&root.join("nope"))
        .unwrap_err()
        .contains("Cannot open connector directory"));
    write(&root.join("a/Cargo.toml"), "[package]\nname = \"a\"\n");
    assert!(Project::load(&root.join("a"))
        .unwrap_err()
        .contains("not inside a Cargo workspace"));
    write(&root.join("b/Cargo.toml"), "[package\n");
    assert!(Project::load(&root.join("b"))
        .unwrap_err()
        .contains("Invalid TOML"));
    write(&root.join("d/Cargo.toml"), "[dependencies]\n");
    assert!(Project::load(&root.join("d"))
        .unwrap_err()
        .contains("has no [package] name"));
    write(&root.join("e/Cargo.toml"), "[package]\nname = \"e\"\n");
    write(&root.join("Cargo.toml"), "[workspace]\nmembers = [\"e\"]\n");
    assert_eq!(
        Project::load(&root.join("e")).unwrap().version,
        "0.0.0",
        "no version anywhere"
    );
    assert!(read_toml(&root.join("missing.toml"))
        .unwrap_err()
        .contains("Cannot read"));
}

#[test]
fn walks_past_broken_manifests() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("Cargo.toml"), "[workspace]\nmembers = [\"c\"]\n");
    write(&root.join("c/Cargo.toml"), "[package]\nname = \"c\"\n");
    write(&root.join("c/sub/Cargo.toml"), "[package\n");
    write(&root.join("c/sub/x.rs"), "");
    assert_eq!(
        Project::package_of(&root.join("c/sub/x.rs")).as_deref(),
        Some("c")
    );
    assert_eq!(
        find_workspace_root(&root.join("c/sub")).unwrap(),
        root.to_path_buf()
    );
}

#[test]
fn missing_keys_are_none_not_a_panic() {
    let doc = "[a]\nb = 1\n".parse().unwrap();
    assert!(toml_get(&doc, &["a", "b"]).is_some());
    assert!(toml_get(&doc, &["a", "nope", "deeper"]).is_none());
    assert!(toml_get(&doc, &["nope"]).is_none());
}

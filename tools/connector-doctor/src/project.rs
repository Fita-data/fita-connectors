//! The connector crate on disk: where it is, its package and binary, and the workspace crates it
//! depends on (where shared protocol types live, so fixes can reach them too).

use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

#[derive(Debug, Clone)]
pub struct Project {
    pub workspace_root: PathBuf,
    /// Absolute path of the connector directory.
    pub dir: PathBuf,
    /// Connector directory relative to the workspace root, with `/` separators.
    pub rel_dir: String,
    /// Directory name, like `source-excel-multisheet`.
    pub name: String,
    pub package: String,
    pub version: String,
    pub binary: String,
    /// Directories of workspace crates the connector depends on by path.
    pub path_deps: Vec<PathBuf>,
}

impl Project {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let dir = dir
            .canonicalize()
            .map_err(|e| format!("Cannot open connector directory {}: {e}", dir.display()))?;
        let manifest_path = dir.join("Cargo.toml");
        let manifest = read_toml(&manifest_path)?;
        let package = toml_get(&manifest, &["package", "name"])
            .and_then(|n| n.as_str())
            .ok_or_else(|| format!("{} has no [package] name", manifest_path.display()))?
            .to_string();
        let workspace_root = find_workspace_root(&dir)?;
        let root_manifest = read_toml(&workspace_root.join("Cargo.toml"))?;
        let version = toml_get(&manifest, &["package", "version"])
            .and_then(|v| v.as_str())
            .or_else(|| {
                toml_get(&root_manifest, &["workspace", "package", "version"])
                    .and_then(|v| v.as_str())
            })
            .unwrap_or("0.0.0")
            .to_string();
        let binary = manifest
            .get("bin")
            .and_then(|b| b.as_array_of_tables())
            .and_then(|bins| bins.iter().next())
            .and_then(|b| b.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or(&package)
            .to_string();

        let mut path_deps = Vec::new();
        for table in ["dependencies", "dev-dependencies"] {
            let Some(deps) = manifest.get(table).and_then(|d| d.as_table_like()) else {
                continue;
            };
            for (name, dep) in deps.iter() {
                let path = if let Some(p) = dep.get("path").and_then(|p| p.as_str()) {
                    Some(dir.join(p))
                } else if dep.get("workspace").and_then(|w| w.as_bool()) == Some(true) {
                    toml_get(&root_manifest, &["workspace", "dependencies", name])
                        .and_then(|d| d.get("path"))
                        .and_then(|p| p.as_str())
                        .map(|p| workspace_root.join(p))
                } else {
                    None
                };
                if let Some(path) = path.and_then(|p| p.canonicalize().ok()) {
                    if !path_deps.contains(&path) {
                        path_deps.push(path);
                    }
                }
            }
        }

        let rel_dir = dir
            .strip_prefix(&workspace_root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| dir.to_string_lossy().into_owned());
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| package.clone());
        Ok(Self {
            workspace_root,
            dir,
            rel_dir,
            name,
            package,
            version,
            binary,
            path_deps,
        })
    }

    /// Crate directories whose Rust sources fixes may edit: the connector and its path deps.
    pub fn crate_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = vec![self.dir.clone()];
        dirs.extend(self.path_deps.iter().cloned());
        dirs
    }

    /// Rust files under `src/` and `tests/` of every crate in [`Project::crate_dirs`].
    pub fn rust_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for dir in self.crate_dirs() {
            for sub in ["src", "tests", "examples"] {
                collect_rs(&dir.join(sub), &mut files);
            }
        }
        files.sort();
        files
    }

    /// Rust files of the connector crate itself.
    pub fn connector_rust_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        collect_rs(&self.dir.join("src"), &mut files);
        files.sort();
        files
    }

    pub fn report_dir(&self) -> PathBuf {
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| self.workspace_root.join("target"));
        target.join("doctor").join(&self.name)
    }

    /// The package a file belongs to: the nearest Cargo.toml with a [package] above it.
    pub fn package_of(file: &Path) -> Option<String> {
        let mut dir = file.parent();
        while let Some(d) = dir {
            let manifest = d.join("Cargo.toml");
            if manifest.is_file() {
                if let Ok(doc) = read_toml(&manifest) {
                    if let Some(name) = doc
                        .get("package")
                        .and_then(|p| p.get("name"))
                        .and_then(|n| n.as_str())
                    {
                        return Some(name.to_string());
                    }
                }
            }
            dir = d.parent();
        }
        None
    }

    pub fn relative(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.workspace_root)
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The item at a key path, or `None` when a key is missing. Indexing with `[]` panics instead.
pub fn toml_get<'a>(doc: &'a DocumentMut, path: &[&str]) -> Option<&'a toml_edit::Item> {
    let mut item = doc.as_item();
    for key in path {
        item = item.get(key)?;
    }
    Some(item)
}

pub fn read_toml(path: &Path) -> Result<DocumentMut, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    text.parse::<DocumentMut>()
        .map_err(|e| format!("Invalid TOML in {}: {e}", path.display()))
}

pub fn find_workspace_root(start: &Path) -> Result<PathBuf, String> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let manifest = d.join("Cargo.toml");
        if manifest.is_file() {
            if let Ok(doc) = read_toml(&manifest) {
                if doc.get("workspace").is_some() {
                    return Ok(d.to_path_buf());
                }
            }
        }
        dir = d.parent();
    }
    Err(format!(
        "{} is not inside a Cargo workspace",
        start.display()
    ))
}

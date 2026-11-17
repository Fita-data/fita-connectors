//! P003: the crate follows the connector layout of docs/CONNECTOR_GUIDE.md. P010: tests live in
//! `tests/`, not in implementation files.

use std::path::{Path, PathBuf};

use syn::visit::{self, Visit};

use crate::finding::{Finding, Location};
use crate::project::Project;
use crate::rust::serde_attrs::is_cfg_test;
use crate::rust::source::ParsedFiles;

/// Files every connector has. `lib.rs` holds the code, so tests in `tests/` can reach it.
const REQUIRED: &[&str] = &[
    "src/main.rs",
    "src/lib.rs",
    "src/spec.rs",
    "src/client.rs",
    "src/streams.rs",
];

fn has_test_files(dir: &Path) -> bool {
    std::fs::read_dir(dir.join("tests"))
        .map(|d| {
            d.flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "rs"))
        })
        .unwrap_or(false)
}

pub fn check(p: &Project) -> Vec<Finding> {
    let mut missing: Vec<String> = REQUIRED
        .iter()
        .filter(|f| !p.dir.join(f).is_file())
        .map(|f| f.to_string())
        .collect();
    if !has_test_files(&p.dir) {
        missing.push("tests/*.rs".into());
    }
    let mut out = Vec::new();
    if !missing.is_empty() {
        out.push(
            Finding::warning(
                "P003",
                format!("The crate is missing {}", missing.join(", ")),
            )
            .key(missing.join(","))
            .manual("Follow the layout in docs/CONNECTOR_GUIDE.md."),
        );
    }
    out.extend(inline_tests(&p.connector_rust_files()).into_iter().map(|(file, line)| {
        let file = p.relative(&file);
        Finding::warning("P010", format!("{} has tests inside the implementation", file.display()))
            .key(file.display().to_string())
            .location(Some(Location { file, line: Some(line) }))
            .manual("Move the tests to a file in the tests folder and test through the public API; make the crate a library (src/lib.rs) if tests need its code.")
    }));
    out
}

/// The first `#[cfg(test)]` item or `#[test]` function of each file: (file, 1-based line).
pub fn inline_tests(files: &[PathBuf]) -> Vec<(PathBuf, usize)> {
    ParsedFiles::load(files)
        .files
        .iter()
        .filter_map(|(file, ast)| {
            let mut finder = TestFinder::default();
            finder.visit_file(ast);
            finder.first.map(|line| (file.path.clone(), line))
        })
        .collect()
}

#[derive(Default)]
struct TestFinder {
    first: Option<usize>,
}

impl<'ast> Visit<'ast> for TestFinder {
    /// Any `#[test]`, or `#[cfg(...)]` that mentions `test`, wherever it is: on modules,
    /// functions, impl blocks or their items.
    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        let is_test = attr.path().is_ident("test") || is_cfg_test(std::slice::from_ref(attr));
        if is_test && self.first.is_none() {
            self.first = Some(attr.pound_token.span.start().line);
        }
        visit::visit_attribute(self, attr);
    }
}

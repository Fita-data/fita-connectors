//! P001: the connector is a member of the workspace.

use std::path::Path;

use crate::finding::Finding;
use crate::fix::plan::FixPlan;
use crate::project::{read_toml, toml_get, Project};

/// Whether a `members` entry covers the crate: the same path, or `dir/*` over its parent.
fn covers(member: &str, rel_dir: &str) -> bool {
    member == rel_dir
        || member
            .strip_suffix("/*")
            .is_some_and(|parent| Path::new(rel_dir).parent() == Some(Path::new(parent)))
}

pub fn check(p: &Project) -> Option<Finding> {
    let root = read_toml(&p.workspace_root.join("Cargo.toml")).ok()?;
    let members = toml_get(&root, &["workspace", "members"])?.as_array()?;
    let listed = members
        .iter()
        .filter_map(|m| m.as_str())
        .any(|m| covers(m, &p.rel_dir));
    (!listed).then(|| {
        Finding::error("P001", format!("{} is not a workspace member", p.rel_dir))
            .key("member")
            .auto(FixPlan::AddWorkspaceMember {
                member: p.rel_dir.clone(),
            })
    })
}

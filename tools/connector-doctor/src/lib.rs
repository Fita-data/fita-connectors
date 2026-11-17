//! connector-doctor finds Airbyte compatibility problems in a connector of this repository,
//! fixes the simple ones, and explains the rest.
//!
//! It builds the connector, runs `spec`, `check`, `discover` and `read` with the configs of the
//! connector's scenario file, and checks everything against the official Airbyte protocol
//! (`schema/airbyte_protocol.json`) and the rules of [`rules::catalogue`].
//!
//! How the crate is organised:
//!
//! - [`execution`]: building and running the connector, and the [`execution::context::Context`]
//!   rules read from.
//! - [`rules`]: one [`rules::Check`] per area, each declaring the rules it reports.
//! - [`fix`]: plans, one [`fix::Fixer`] strategy per kind of plan, and the loop that applies
//!   and verifies them.
//! - [`rust`] and [`spec_source`]: reading and editing Rust sources and the connector spec.
//! - [`scenario`]: the test scenario of a connector, one [`scenario::ScenarioFormat`] per file
//!   format.
//! - [`report`]: the result, one [`report::Renderer`] per output.
//! - [`cli`]: the command line.

pub mod cli;
pub mod execution;
pub mod file_edit;
pub mod finding;
pub mod fix;
pub mod project;
pub mod prompt;
pub mod protocol;
pub mod report;
pub mod rules;
pub mod rust;
pub mod scenario;
pub mod spec_source;
pub mod templates;

use std::path::PathBuf;

use serde_json::Value;

use execution::context::Context;
use finding::Finding;
use project::Project;
use rules::Layer;
use scenario::Format;

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub connector: PathBuf,
    /// Scenario file to use instead of the one in the connector directory.
    pub scenario: Option<PathBuf>,
    /// Which format to pick when the connector has both scenario files.
    pub format: Option<Format>,
    /// Only these layers. Empty means all.
    pub layers: Vec<Layer>,
    /// Only findings of these rule ids. Empty means all.
    pub rules: Vec<String>,
    /// Where to write configs, fixtures and run files. Defaults to target/doctor/<connector>/work.
    pub work_dir: Option<PathBuf>,
}

pub struct Checked {
    pub project: Project,
    pub findings: Vec<Finding>,
    pub spec: Option<Value>,
    pub scenario: Option<PathBuf>,
}

/// Builds the connector and runs every selected rule.
pub fn check(options: &Options) -> Result<Checked, String> {
    let project = Project::load(&options.connector)?;
    let ctx = Context::new(
        project.clone(),
        options.scenario.clone(),
        options.format,
        options.work_dir.clone(),
    );
    let mut findings = rules::run_all(&ctx, &options.layers);
    let root = format!("{}/", project.workspace_root.display());
    for f in &mut findings {
        f.how_to_fix = f.how_to_fix.replace(&root, "");
        f.title = f.title.replace(&root, "");
        for e in &mut f.evidence {
            *e = e.replace(&root, "");
        }
    }
    if !options.rules.is_empty() {
        findings.retain(|f| options.rules.iter().any(|r| r.eq_ignore_ascii_case(f.rule)));
    }
    Ok(Checked {
        spec: ctx.spec().cloned(),
        scenario: ctx.scenario.as_ref().map(|s| s.file.clone()),
        findings,
        project,
    })
}

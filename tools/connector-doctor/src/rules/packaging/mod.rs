//! P rules: the files that make the connector installable in Airbyte, and the workspace, layout
//! and scenario around it. One module per file or concern.

mod dockerfile;
mod layout;
mod metadata;
mod placeholders;
mod readme;
mod scenario_file;
mod workspace;

pub use dockerfile::{readiness_problems, DockerfileFacts};
pub use layout::inline_tests;
pub use metadata::connector_subtype;

use super::{Check, Layer, RuleDoc};
use crate::execution::context::Context;
use crate::finding::{truncate, Finding};

const RULES: &[RuleDoc] = &[
    rule!("P001", Packaging, Auto, "The connector is a workspace member",
        "Workspace builds, tests and the Dockerfile build only see members."),
    rule!("P002", Packaging, Manual, "The connector builds",
        "Nothing else can be checked until it builds."),
    rule!("P003", Packaging, Manual, "The crate follows the connector layout",
        "docs/CONNECTOR_GUIDE.md: main.rs for commands, spec.rs, client.rs, streams.rs and protocol tests."),
    rule!("P004", Packaging, Auto, "The README covers configuration, permissions and limits",
        "Users configure the connector from the README in Airbyte."),
    rule!("P005", Packaging, Auto, "The README configuration table matches the spec",
        "A stale table documents fields that do not exist."),
    rule!("P006", Packaging, Auto, "The Dockerfile is Airbyte-ready",
        "Airbyte runs connectors as images: it needs AIRBYTE_ENTRYPOINT equal to the entrypoint, the io.airbyte labels, a shell, and a non-root user."),
    rule!("P007", Packaging, Auto, "metadata.yaml exists and matches the crate",
        "Airbyte tooling and Fita read the image name, version and definition id from it."),
    rule!("P008", Packaging, Decision, "Placeholders left by the doctor are filled in",
        "Generated files mark values only a person knows."),
    rule!("P009", Packaging, Manual, "A scenario file describes how to test the connector",
        "Without configs the doctor can only run spec."),
    rule!("P010", Packaging, Manual, "Tests live in the tests folder",
        "Repository convention: implementation files hold no tests, so src/ stays readable and every test runs through the public API."),
];

pub struct PackagingCheck;

impl Check for PackagingCheck {
    fn layer(&self) -> Layer {
        Layer::Packaging
    }

    fn rules(&self) -> &'static [RuleDoc] {
        RULES
    }

    fn run(&self, ctx: &Context) -> Vec<Finding> {
        let p = &ctx.project;
        let mut out = Vec::new();
        out.extend(workspace::check(p));
        out.extend(builds(ctx));
        out.extend(layout::check(p));
        out.extend(readme::check(ctx));
        out.extend(dockerfile::check(p));
        out.extend(metadata::check(p));
        out.extend(placeholders::check(p));
        out.extend(scenario_file::check(ctx));
        out
    }
}

/// P002
fn builds(ctx: &Context) -> Option<Finding> {
    let error = ctx.build_error.as_ref()?;
    Some(
        Finding::error("P002", "The connector does not build")
            .key("build")
            .evidence(truncate(error, 1500))
            .manual("Fix the compile errors. No other rule that runs the connector can run until it builds."),
    )
}

//! Rules, and the checks that implement them.
//!
//! A [`Check`] is a strategy for one area of the connector. It declares the rules it reports
//! ([`RuleDoc`]) next to the code that finds them, and [`registry`] lists every check in the
//! order they run. To add a rule, add it to the `RULES` of the check that finds it; to add an
//! area, implement [`Check`] and register it.

/// A [`RuleDoc`] literal: `rule!("W001", Wire, Manual, "title", "why it matters")`.
macro_rules! rule {
    ($id:literal, $layer:ident, $fix:ident, $title:literal, $why:literal) => {
        $crate::rules::RuleDoc {
            id: $id,
            layer: $crate::rules::Layer::$layer,
            title: $title,
            fix: $crate::finding::FixClass::$fix,
            why: $why,
        }
    };
}

pub mod connection;
pub mod data;
pub mod discover;
pub mod packaging;
pub mod read;
pub mod schema;
pub mod spec;
pub mod support;
pub mod tolerance;
pub mod wire;

use std::collections::BTreeSet;
use std::fmt;

use crate::execution::context::Context;
use crate::finding::{Finding, FixClass};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum Layer {
    /// What the connector writes: one valid protocol message per line, with official keys.
    Wire,
    /// What the connector accepts: every catalog, state and config shape Airbyte may send.
    Tolerance,
    Spec,
    Check,
    Discover,
    Read,
    /// Dockerfile, metadata.yaml, README, workspace, layout and scenario files.
    Packaging,
    /// Test data must be synthetic.
    Data,
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Layer::Wire => "wire",
            Layer::Tolerance => "tolerance",
            Layer::Spec => "spec",
            Layer::Check => "check",
            Layer::Discover => "discover",
            Layer::Read => "read",
            Layer::Packaging => "packaging",
            Layer::Data => "data",
        };
        f.write_str(name)
    }
}

#[derive(Debug)]
pub struct RuleDoc {
    pub id: &'static str,
    pub layer: Layer,
    pub title: &'static str,
    /// The usual fix class. Some findings of a rule can differ, for example an unknown key with
    /// an official spelling is fixed automatically and one without is manual.
    pub fix: FixClass,
    pub why: &'static str,
}

pub trait Check {
    /// The layer `--layer` selects the check by.
    fn layer(&self) -> Layer;
    /// The rules the check reports.
    fn rules(&self) -> &'static [RuleDoc];
    fn run(&self, ctx: &Context) -> Vec<Finding>;
}

/// Every check, in the order they run. The secret leak and wire checks come last because they
/// look at the output of every run the others made.
pub fn registry() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(packaging::PackagingCheck),
        Box::new(data::DataCheck),
        Box::new(spec::SpecCheck),
        Box::new(connection::ConnectionCheck),
        Box::new(discover::DiscoverCheck),
        Box::new(read::ReadCheck),
        Box::new(tolerance::ToleranceCheck),
        Box::new(read::SecretLeakCheck),
        Box::new(wire::WireCheck),
    ]
}

/// Every rule, by layer and id.
pub fn catalogue() -> Vec<&'static RuleDoc> {
    let mut rules: Vec<&'static RuleDoc> = registry().iter().flat_map(|c| c.rules()).collect();
    rules.sort_by_key(|r| (r.layer, r.id));
    rules
}

pub fn doc(id: &str) -> Option<&'static RuleDoc> {
    catalogue()
        .into_iter()
        .find(|r| r.id.eq_ignore_ascii_case(id))
}

/// Runs the checks of the selected layers (all when empty) and returns their findings, each
/// with the reason its rule matters.
pub fn run_all(ctx: &Context, layers: &[Layer]) -> Vec<Finding> {
    let mut seen = BTreeSet::new();
    registry()
        .iter()
        .filter(|c| layers.is_empty() || layers.contains(&c.layer()))
        .flat_map(|c| c.run(ctx))
        .filter(|f| seen.insert(f.fingerprint()))
        .map(|mut f| {
            f.why = doc(f.rule).map(|d| d.why).unwrap_or_default().to_string();
            f
        })
        .collect()
}

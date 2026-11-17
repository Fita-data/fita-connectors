//! Fixing findings: plans, the strategies that carry them out, and the loop that applies and
//! verifies them.
//!
//! - [`plan`]: what a fix does, as data, and the questions for decision fixes.
//! - [`fixer`]: the [`Fixer`] strategy and the [`fixer_for`] factory; [`fixers`] has one
//!   strategy per kind of plan.
//! - [`transaction`]: writes a plan with backups and rolls it back.
//! - [`verify`]: decides whether an applied fix worked.
//! - [`engine`]: the loop over findings.

pub mod engine;
pub mod fixer;
pub mod fixers;
pub mod plan;
pub mod rustfmt;
pub mod transaction;
pub mod verify;

pub use engine::{run_fixes, FixOutcome, FixRun, FixStatus};
pub use fixer::{edits_for, fixer_for, preview, FixContext, Fixer};
pub use rustfmt::format_rust;
pub use verify::Recheck;

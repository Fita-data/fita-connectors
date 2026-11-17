//! Running the connector the way the Airbyte platform does.
//!
//! - [`process`]: one process with a timeout, and its parsed output.
//! - [`runner`]: the connector commands and a log of every run.
//! - [`cargo`]: building the connector and running its fixture example.
//! - [`fixtures`]: writing the scenario fixtures before the connector runs.
//! - [`context`]: everything a rule needs, with the runs rules share.

pub mod cargo;
pub mod context;
pub mod fixtures;
pub mod process;
pub mod runner;

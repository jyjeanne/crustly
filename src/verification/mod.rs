//! The verification engine (docs/verification-engine.md, ADR 0011): Crustly
//! runs the project's checks itself, and its verdict comes from their exit
//! codes.
//!
//! This module knows nothing of models, the terminal or the database
//! (`scripts/check-project-layering.sh`): who may run a check is asked
//! through [`engine::Authorizer`], progress goes to [`engine::Watcher`].
//! `llm::agent::service::gate` connects it to the agent loop.

pub mod attempts;
pub mod check;
pub mod config;
pub mod diagnostics;
pub mod engine;
pub mod feedback;
pub mod flags;
pub mod output;
pub mod propose;
pub mod report;
pub mod restore;
pub mod state;

pub use check::{Check, Kind};
pub use config::Checks;
pub use diagnostics::{Diagnostic, Origin, Severity};
pub use engine::Engine;
pub use report::{CheckResult, NotRun, Outcome, Report, Verdict};
pub use state::{SourceState, StateCache};

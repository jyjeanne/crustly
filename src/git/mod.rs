//! Git as the safety net under the agent (docs/git-checkpoints.md, ADR 0011).
//!
//! This module never decides for the user: it says what an operation would
//! lose, keeps what is needed to go back, and refuses the rest. It must not
//! use `crate::llm::provider` (scripts/check-project-layering.sh).

pub mod loss;
pub mod policy;
#[cfg(test)]
pub(crate) mod test_support;

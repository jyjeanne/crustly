//! Project intelligence: the project profile (`/init`) and the repo map
//! (`/map`). Specification: `docs/project-intelligence.md`, ADR 0009.
//!
//! Everything here is deterministic and works without a model. The only
//! component that calls one is `llm::agent::project_annotator`; this module
//! must not refer to the provider layer (`scripts/check-project-layering.sh`
//! fails when it does).

pub mod block;
pub mod check;
pub mod convention;
pub mod dangerous;
pub mod discovery;
pub mod index;
pub mod init;
pub mod inventory;
pub mod manifest;
pub mod map;
pub mod profile;
pub mod report;
pub mod root;
pub mod symbols;
pub mod text_filter;
pub mod workflow;
pub mod write;

use sha2::{Digest, Sha256};

/// What stopped a run. The code in front of each message is stable.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("E_NO_ROOT: no project root found from {0}; pass --root <PATH>")]
    NoRoot(String),
    #[error("E_READONLY: {0} cannot be written")]
    ReadOnly(String),
    #[error("E_MARKERS: {file}: {reason}")]
    Markers { file: String, reason: String },
    #[error("E_SCHEMA: {0}")]
    Schema(String),
    #[error("E_CONFLICT: {0} changed while /init was running; run it again")]
    Conflict(String),
    #[error("E_LOCKED: another /init is running in this project")]
    Locked,
    #[error("E_WRITE: {0}")]
    Write(String),
    #[error("E_DISCOVERY: {0}")]
    Discovery(String),
    #[error("E_TIMEOUT: discovery did not finish in time; the partial result was not written")]
    Timeout,
    #[error("interrupted")]
    Interrupted,
}

impl ProjectError {
    /// The process exit code (spec §11.1).
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::NoRoot(_) | Self::Discovery(_) | Self::Timeout | Self::Schema(_) => 3,
            Self::ReadOnly(_) | Self::Markers { .. } | Self::Conflict(_) | Self::Write(_) => 4,
            Self::Locked => 5,
            Self::Interrupted => 130,
        }
    }
}

/// Lowercase hex SHA-256 of `bytes`.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// When to stop: a deadline and the user's cancellation.
#[derive(Debug, Clone, Default)]
pub struct StopSignal {
    pub deadline: Option<std::time::Instant>,
    pub cancel: tokio_util::sync::CancellationToken,
}

impl StopSignal {
    pub fn within(duration: std::time::Duration) -> Self {
        Self {
            deadline: std::time::Instant::now().checked_add(duration),
            ..Self::default()
        }
    }

    pub fn timed_out(&self) -> bool {
        self.deadline
            .is_some_and(|d| std::time::Instant::now() >= d)
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn should_stop(&self) -> bool {
        self.cancelled() || self.timed_out()
    }
}

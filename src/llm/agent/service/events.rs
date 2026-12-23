//! What a running request reports while it runs (docs/tui-redesign.md §8.1).
//! Reporting never blocks nor fails the request: nobody may be listening.

use crate::llm::agent::project_memory::call_target;
use crate::llm::tools::{FileChange, SubAgentReport};
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// What a running request reports, in the order it happens.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// The model is called again: the text that follows belongs to another
    /// reply than the text before.
    NextReply,
    /// More text of the reply in progress.
    Text(String),
    /// A tool call begins. One `ToolFinished` with its `call_id` follows,
    /// whatever happens to it.
    ToolStarted {
        call_id: String,
        name: String,
        /// Its path, command, pattern or URL, shortened.
        target: Option<String>,
    },
    ToolFinished {
        call_id: String,
        outcome: ToolOutcome,
    },
    /// A tool changed these files.
    FilesChanged(Vec<FileChange>),
    /// A sub-agent was queued, started or ended. The one event that can come
    /// after the end of the request: sub-agents also work in the background.
    SubAgentChanged(SubAgentReport),
    /// Older messages made room, in tokens.
    ContextCompacted { before: u32, after: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolStatus {
    Ok,
    Failed,
    /// It lacked permission.
    Denied,
    Cancelled,
}

/// How a tool call ended.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ToolOutcome {
    pub status: ToolStatus,
    /// Its result in a few words: "142 lines".
    pub summary: Option<String>,
    /// Lines added and removed.
    pub diff: Option<(u32, u32)>,
    /// The end of its output, when it failed.
    pub tail: Vec<String>,
    /// Without the time the user took to allow it.
    pub elapsed: Duration,
}

/// What one tool call came to, but for its time.
pub(super) struct CallReport {
    pub status: ToolStatus,
    pub summary: Option<String>,
    pub tail: Vec<String>,
    pub changes: Vec<FileChange>,
}

impl CallReport {
    pub fn new(status: ToolStatus) -> Self {
        Self {
            status,
            summary: None,
            tail: Vec::new(),
            changes: Vec::new(),
        }
    }

    /// A call that failed saying `message`.
    pub fn failed(message: &str) -> Self {
        const LINES: usize = 3;
        const LINE_CHARS: usize = 200;
        let lines = message.lines().filter(|line| !line.trim().is_empty());
        let mut tail: Vec<String> = lines
            .rev()
            .take(LINES)
            .map(|line| line.chars().take(LINE_CHARS).collect())
            .collect();
        tail.reverse();
        Self {
            tail,
            ..Self::new(ToolStatus::Failed)
        }
    }
}

/// Who listens to a request.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Listeners<'a> {
    /// Hears everything.
    pub events: Option<&'a UnboundedSender<AgentEvent>>,
    /// Hears of changed files only.
    pub changes: Option<&'a UnboundedSender<AgentEvent>>,
}

impl<'a> Listeners<'a> {
    fn tell(&self, event: AgentEvent) {
        if let Some(events) = self.events {
            let _ = events.send(event);
        }
    }

    /// Report that a call begins.
    pub fn start(self, call_id: &str, name: &str, input: &Value) -> RunningCall<'a> {
        self.tell(AgentEvent::ToolStarted {
            call_id: call_id.to_string(),
            name: name.to_string(),
            target: call_target(input),
        });
        RunningCall {
            listeners: self,
            call_id: call_id.to_string(),
            since: Instant::now(),
            finished: false,
        }
    }
}

/// A call that was reported as started. Dropped before it finished, it is
/// reported as cancelled.
pub(super) struct RunningCall<'a> {
    listeners: Listeners<'a>,
    call_id: String,
    since: Instant,
    finished: bool,
}

impl RunningCall<'_> {
    /// Count its time from now on.
    pub fn restart_clock(&mut self) {
        self.since = Instant::now();
    }

    pub fn finish(mut self, report: CallReport) {
        self.report(report);
    }

    fn report(&mut self, report: CallReport) {
        self.finished = true;
        let mut diff = None;
        if !report.changes.is_empty() {
            let sum = |count: fn(&FileChange) -> u32| report.changes.iter().map(count).sum();
            diff = Some((sum(|c| c.added), sum(|c| c.removed)));
            let event = AgentEvent::FilesChanged(report.changes);
            if let Some(to) = self.listeners.events.or(self.listeners.changes) {
                let _ = to.send(event);
            }
        }
        self.listeners.tell(AgentEvent::ToolFinished {
            call_id: std::mem::take(&mut self.call_id),
            outcome: ToolOutcome {
                status: report.status,
                summary: report.summary,
                diff,
                tail: report.tail,
                elapsed: self.since.elapsed(),
            },
        });
    }
}

impl Drop for RunningCall<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.report(CallReport::new(ToolStatus::Cancelled));
        }
    }
}

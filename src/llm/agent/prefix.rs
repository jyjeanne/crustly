//! Prompt-prefix stability (Strata spec v1.6 §5.2, ADR-011, M-18).
//!
//! A local server such as Strata or llama.cpp reuses its KV cache only for
//! the part of a new prompt that starts with exactly the tokens it has
//! already read. [`PrefixTracker`] compares each request with the previous
//! one sent through the same agent and reports the first place where it
//! stops extending it: the model, the system prompt, the tool list, or the
//! history at message *i*. Everything after that point is read again.
//!
//! Observation only: nothing changes in the requests. It logs at debug
//! level, by size and position, never content (NFR-02), and keeps counters
//! for tests and measurements, so that time-to-first-token spikes can be
//! attributed before any change to the prompt is proposed.

use crate::llm::provider::LLMRequest;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

fn hash_of<T: serde::Serialize + ?Sized>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    // Serialization of these types cannot fail; an empty string still
    // yields a stable hash if it ever did.
    serde_json::to_string(value)
        .unwrap_or_default()
        .hash(&mut hasher);
    hasher.finish()
}

/// What a request starts with, as hashes and sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    model: u64,
    system: u64,
    system_len: usize,
    tools: u64,
    tool_count: usize,
    messages: Vec<u64>,
}

impl Snapshot {
    fn of(request: &LLMRequest) -> Self {
        Snapshot {
            model: hash_of(&request.model),
            system: hash_of(&request.system),
            system_len: request.system.as_deref().map_or(0, str::len),
            tools: hash_of(&request.tools),
            tool_count: request.tools.as_ref().map_or(0, Vec::len),
            messages: request.messages.iter().map(hash_of).collect(),
        }
    }
}

/// How a request relates to the previous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixChange {
    /// The first request seen.
    First,
    /// The previous request is a prefix of this one: only new messages.
    Extended,
    /// Another model name.
    Model,
    /// The system prompt changed (its length before and after, in bytes).
    SystemPrompt { before: usize, after: usize },
    /// The tool list changed (tool counts before and after).
    Tools { before: usize, after: usize },
    /// Message `at` (0-based) differs or is gone; `previous` messages were
    /// sent before.
    History { at: usize, previous: usize },
}

impl PrefixChange {
    /// Whether the server can reuse everything it read for the previous
    /// request.
    pub fn is_stable(self) -> bool {
        matches!(self, PrefixChange::First | PrefixChange::Extended)
    }

    fn kind(self) -> &'static str {
        match self {
            PrefixChange::First => "first",
            PrefixChange::Extended => "extended",
            PrefixChange::Model => "model",
            PrefixChange::SystemPrompt { .. } => "system_prompt",
            PrefixChange::Tools { .. } => "tools",
            PrefixChange::History { .. } => "history",
        }
    }
}

fn compare(old: &Snapshot, new: &Snapshot) -> PrefixChange {
    if old.model != new.model {
        return PrefixChange::Model;
    }
    if old.system != new.system {
        return PrefixChange::SystemPrompt {
            before: old.system_len,
            after: new.system_len,
        };
    }
    if old.tools != new.tools {
        return PrefixChange::Tools {
            before: old.tool_count,
            after: new.tool_count,
        };
    }
    match old
        .messages
        .iter()
        .zip(&new.messages)
        .position(|(a, b)| a != b)
    {
        Some(at) => PrefixChange::History {
            at,
            previous: old.messages.len(),
        },
        None if new.messages.len() < old.messages.len() => PrefixChange::History {
            at: new.messages.len(),
            previous: old.messages.len(),
        },
        None => PrefixChange::Extended,
    }
}

/// Counts of each kind of change, for tests and reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrefixStats {
    pub requests: usize,
    pub extended: usize,
    pub model: usize,
    pub system_prompt: usize,
    pub tools: usize,
    pub history: usize,
    /// Every change in order, oldest first (at most 256 kept).
    pub changes: Vec<PrefixChange>,
}

/// Tracks the prefix of the requests one agent sends.
#[derive(Debug, Default)]
pub struct PrefixTracker {
    state: Mutex<(Option<Snapshot>, PrefixStats)>,
}

impl PrefixTracker {
    /// Record `request` and say how it relates to the previous one.
    pub fn observe(&self, request: &LLMRequest) -> PrefixChange {
        let snapshot = Snapshot::of(request);
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let (last, stats) = &mut *guard;
        let change = last
            .as_ref()
            .map_or(PrefixChange::First, |old| compare(old, &snapshot));
        stats.requests += 1;
        match change {
            PrefixChange::First => {}
            PrefixChange::Extended => stats.extended += 1,
            PrefixChange::Model => stats.model += 1,
            PrefixChange::SystemPrompt { .. } => stats.system_prompt += 1,
            PrefixChange::Tools { .. } => stats.tools += 1,
            PrefixChange::History { .. } => stats.history += 1,
        }
        if stats.changes.len() < 256 {
            stats.changes.push(change);
        }
        *last = Some(snapshot);
        drop(guard);

        match change {
            PrefixChange::First | PrefixChange::Extended => {}
            PrefixChange::SystemPrompt { before, after } => tracing::debug!(
                change = change.kind(),
                "Prompt prefix changed: system prompt ({before} -> {after} bytes); the server \
                 reads the whole prompt again"
            ),
            PrefixChange::Tools { before, after } => tracing::debug!(
                change = change.kind(),
                "Prompt prefix changed: tool list ({before} -> {after} tools)"
            ),
            PrefixChange::History { at, previous } => tracing::debug!(
                change = change.kind(),
                "Prompt prefix changed: history differs from message {at} of {previous}; \
                 the cache is reused up to there"
            ),
            PrefixChange::Model => {
                tracing::debug!(change = change.kind(), "Prompt prefix changed: model")
            }
        }
        change
    }

    pub fn stats(&self) -> PrefixStats {
        match self.state.lock() {
            Ok(g) => g.1.clone(),
            Err(poisoned) => poisoned.into_inner().1.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::provider::{Message, Tool};

    fn tool(name: &str) -> Tool {
        Tool {
            name: name.to_string(),
            description: String::new(),
            input_schema: serde_json::json!({"type": "object"}),
        }
    }

    fn request(system: &str, tools: &[&str], messages: &[&str]) -> LLMRequest {
        let mut r = LLMRequest::new(
            "m",
            messages
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    if i % 2 == 0 {
                        Message::user(*t)
                    } else {
                        Message::assistant(*t)
                    }
                })
                .collect(),
        )
        .with_system(system);
        if !tools.is_empty() {
            r = r.with_tools(tools.iter().map(|t| tool(t)).collect());
        }
        r
    }

    #[test]
    fn appending_messages_keeps_the_prefix() {
        let t = PrefixTracker::default();
        assert_eq!(
            t.observe(&request("sys", &["read"], &["a"])),
            PrefixChange::First
        );
        assert_eq!(
            t.observe(&request("sys", &["read"], &["a", "b", "c"])),
            PrefixChange::Extended
        );
        // The same request again is a prefix of itself.
        assert_eq!(
            t.observe(&request("sys", &["read"], &["a", "b", "c"])),
            PrefixChange::Extended
        );
        let s = t.stats();
        assert_eq!((s.requests, s.extended), (3, 2));
        assert!(s.changes.iter().all(|c| c.is_stable()));
    }

    #[test]
    fn the_earliest_change_is_reported() {
        let t = PrefixTracker::default();
        t.observe(&request("sys", &["read"], &["a", "b"]));
        assert_eq!(
            t.observe(&request("system!", &["read", "write"], &["x"])),
            PrefixChange::SystemPrompt {
                before: 3,
                after: 7
            }
        );
        assert_eq!(
            t.observe(&request("system!", &[], &["x"])),
            PrefixChange::Tools {
                before: 2,
                after: 0
            }
        );
        assert_eq!(
            t.observe(&request("system!", &[], &["x", "y", "z"])),
            PrefixChange::Extended
        );
        assert_eq!(
            t.observe(&request("system!", &[], &["x", "Y", "z"])),
            PrefixChange::History { at: 1, previous: 3 }
        );
        // Dropping messages (compaction) is a history change too.
        assert_eq!(
            t.observe(&request("system!", &[], &["x"])),
            PrefixChange::History { at: 1, previous: 3 }
        );
        let mut other = request("system!", &[], &["x"]);
        other.model = "other".into();
        assert_eq!(t.observe(&other), PrefixChange::Model);
        let s = t.stats();
        assert_eq!(
            (s.system_prompt, s.tools, s.history, s.model, s.extended),
            (1, 1, 2, 1, 1)
        );
    }
}

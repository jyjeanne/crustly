//! Long-term memory in the TUI: the `/remember`, `/forget` and `/memory`
//! commands, and the `/memories` screen (docs/tui-redesign.md §7.10).

use super::app::App;
use super::events::AppMode;
use super::keymap;
use super::lists::{holds, moved, Confirm, Confirmed};
use crate::memory::model::{Memory, MemoryCategory, MemoryScope, MemoryStatus};
use anyhow::Result;
use crossterm::event::KeyEvent;
use uuid::Uuid;

/// Shown when there is no memory to show or to change.
pub(super) const MEMORY_OFF: &str = "Long-term memory is off ([memory] long_term in the config).";

/// The memories the `/memories` screen shows: the rows that pass the scope
/// and category filters and hold `query`, in their loaded order.
pub fn visible_memories<'a>(view: &'a MemoryView, query: &str) -> Vec<&'a Memory> {
    view.rows
        .iter()
        .filter(|m| match view.scope {
            1 => matches!(m.scope, MemoryScope::Project(_)),
            2 => matches!(m.scope, MemoryScope::Global),
            _ => true,
        })
        .filter(|m| view.category.is_none_or(|c| m.category == c))
        .filter(|m| holds(query, &[&m.content]))
        .collect()
}

/// State of the `/memories` screen.
#[derive(Debug, Default, Clone)]
pub struct MemoryView {
    /// Rows loaded from the store: pending first, then active.
    pub rows: Vec<Memory>,
    /// Index into the visible rows.
    pub selected: usize,
    /// 0: all, 1: project, 2: global.
    pub scope: u8,
    /// None: any category.
    pub category: Option<MemoryCategory>,
    /// Whether the selected memory's details are shown where they take rows
    /// from the list.
    pub detail: bool,
    /// The selected memory's history: (event, actor, time).
    pub history: Vec<(String, String, chrono::DateTime<chrono::Utc>)>,
    /// What went wrong with the last action.
    pub note: String,
    /// Whether there is a memory at all.
    pub off: bool,
    /// The embedding model and how much it has indexed. None: only words are
    /// compared.
    pub embedding: Option<String>,
}

impl MemoryView {
    /// How many memories wait for the user.
    pub fn to_review(&self) -> usize {
        let pending = |m: &&Memory| m.status == MemoryStatus::Pending;
        self.rows.iter().filter(pending).count()
    }
}

impl App {
    /// `/remember [--global] <text>`: save a memory now, without the model.
    pub(super) async fn remember_command(&mut self, args: &str) {
        use crate::memory::model::{MemorySource, NewMemory, SaveOutcome};
        let (global, text) = match args.strip_prefix("--global") {
            Some(rest) => (true, rest.trim()),
            None => (false, args),
        };
        if text.is_empty() {
            self.push_memory_note("Usage: /remember [--global] <text to remember>".to_string());
            return;
        }
        let Some(store) = self.memory.clone() else {
            self.push_memory_note(MEMORY_OFF.to_string());
            return;
        };
        let project = crate::memory::project::identify(&self.working_directory);
        if let Err(err) = store.register_project(&project).await {
            self.push_memory_note(format!("Could not record this project: {err}"));
            return;
        }
        let scope = if global {
            MemoryScope::Global
        } else {
            MemoryScope::Project(project.id.clone())
        };
        let category = if global {
            MemoryCategory::Preference
        } else {
            MemoryCategory::Fact
        };
        let outcome = store
            .save(NewMemory {
                content: text.to_string(),
                scope,
                category,
                source: MemorySource::User,
                importance: 4,
                replaces: None,
                session_id: None,
                expires_at: None,
            })
            .await;
        match outcome {
            Ok(SaveOutcome::Created(_)) => self.announce_memory_saves(),
            Ok(SaveOutcome::Duplicate(_)) => {
                self.push_memory_note("That is already remembered.".to_string())
            }
            Ok(SaveOutcome::Rejected(reason)) => {
                self.push_memory_note(format!("Not saved: {reason}"))
            }
            Err(err) => self.push_memory_note(format!("Could not save: {err}")),
        }
    }

    /// `/forget <id> [--yes]`: show the memory, then delete it once confirmed.
    /// The chat has no modal prompt, so the confirmation is typing `--yes`.
    pub(super) async fn forget_command(&mut self, args: &str) {
        let mut parts = args.split_whitespace();
        let Some(prefix) = parts.next() else {
            self.push_memory_note("Usage: /forget <id> [--yes]".to_string());
            return;
        };
        let confirmed = parts.any(|p| p == "--yes");
        let Some(store) = self.memory.clone() else {
            self.push_memory_note(MEMORY_OFF.to_string());
            return;
        };
        let matches = match store.find(prefix).await {
            Ok(matches) => matches,
            Err(err) => {
                self.push_memory_note(format!("Lookup failed: {err}"));
                return;
            }
        };
        let [memory] = matches.as_slice() else {
            self.push_memory_note(if matches.is_empty() {
                format!("No memory with id {prefix}.")
            } else {
                format!(
                    "The id {prefix} matches {} memories; use a longer prefix.",
                    matches.len()
                )
            });
            return;
        };
        let short = &memory.id.simple().to_string()[..8];
        if !confirmed {
            self.push_memory_note(format!(
                "Forget [m:{short}] \"{}\"? Type /forget {short} --yes to delete it for good.",
                memory.content
            ));
            return;
        }
        let content = memory.content.clone();
        match store.forget(memory.id, "user").await {
            Ok(()) => self.push_memory_note(format!("Forgot [m:{short}] \"{content}\".")),
            Err(err) => self.push_memory_note(format!("Could not forget: {err}")),
        }
    }

    /// `/memory`: the memories of this project and the global ones.
    pub(super) async fn memory_command(&mut self) {
        let Some(store) = self.memory.clone() else {
            self.push_memory_note(MEMORY_OFF.to_string());
            return;
        };
        let project = crate::memory::project::identify(&self.working_directory);
        let memories = match store.list(&project, false).await {
            Ok(memories) => memories,
            Err(err) => {
                self.push_memory_note(format!("Could not read memory: {err}"));
                return;
            }
        };
        if memories.is_empty() {
            self.push_memory_note("No memories yet. Use /remember <text> to add one.".to_string());
            return;
        }
        const SHOWN: usize = 30;
        let mut lines = vec![format!(
            "Memories for {} and global ({})",
            project.name,
            memories.len()
        )];
        for memory in memories.iter().take(SHOWN) {
            let scope = match memory.scope {
                MemoryScope::Global => "global",
                MemoryScope::Project(_) => "project",
            };
            lines.push(format!(
                "- [{} · {scope} · m:{}] {}",
                memory.category.as_str(),
                &memory.id.simple().to_string()[..8],
                memory.content
            ));
        }
        if memories.len() > SHOWN {
            lines.push(format!(
                "…and {} more: crustly memory list",
                memories.len() - SHOWN
            ));
        }
        self.push_memory_note(lines.join("\n"));
    }

    /// Open `/memories`: load this project's memories and the global ones.
    pub async fn open_memory_view(&mut self) {
        self.memory_view = MemoryView::default();
        let _ = self.switch_mode(AppMode::Memory).await;
        self.reload_memory_rows().await;
    }

    /// Load the rows and the embedding status from the store.
    async fn reload_memory_rows(&mut self) {
        let Some(store) = self.memory.clone() else {
            self.memory_view.rows.clear();
            self.memory_view.off = true;
            return;
        };
        let project = crate::memory::project::identify(&self.working_directory);
        let mut rows = store.pending(&project).await.unwrap_or_default();
        for memory in store.list(&project, false).await.unwrap_or_default() {
            if !rows.iter().any(|r| r.id == memory.id) {
                rows.push(memory);
            }
        }
        self.memory_view.rows = rows;
        self.memory_view.embedding = match store.embedding_status().await {
            Ok(Some((model, indexed, active))) => {
                Some(format!("{model}, {indexed} of {active} indexed"))
            }
            _ => None,
        };
        let visible = visible_memories(&self.memory_view, &self.filter.query).len();
        self.memory_view.selected = self.memory_view.selected.min(visible.saturating_sub(1));
        self.load_memory_history().await;
    }

    /// The history of the selected memory.
    async fn load_memory_history(&mut self) {
        self.memory_view.history.clear();
        let (Some(store), Some(memory)) = (self.memory.clone(), self.selected_memory()) else {
            return;
        };
        if let Ok(events) = store.events(memory.id).await {
            self.memory_view.history = events;
        }
    }

    /// Keys on the `/memories` screen.
    pub(super) async fn handle_memory_key(&mut self, event: KeyEvent) -> Result<()> {
        if self.filter_key(&event) {
            self.load_memory_history().await;
            return Ok(());
        }
        let visible = visible_memories(&self.memory_view, &self.filter.query).len();
        if let Some(to) = moved(&event, self.memory_view.selected, visible) {
            self.memory_view.selected = to;
            self.load_memory_history().await;
            return Ok(());
        }
        self.memory_view.note.clear();
        if keymap::BACK.pressed(&event) {
            self.switch_mode(AppMode::Chat).await?;
        } else if keymap::OPEN.pressed(&event) && self.memory_view.off {
            self.open_settings_on("long_term").await?;
        } else if keymap::OPEN.pressed(&event) {
            self.memory_view.detail = !self.memory_view.detail;
        } else if keymap::REMEMBER.pressed(&event) {
            self.switch_mode(AppMode::Chat).await?;
            self.prefill("/remember ");
        } else if keymap::SCOPE.pressed(&event) {
            self.memory_view.scope = (self.memory_view.scope + 1) % 3;
            self.memory_view.selected = 0;
            self.load_memory_history().await;
        } else if keymap::CATEGORY.pressed(&event) {
            use MemoryCategory::*;
            const ALL: [MemoryCategory; 6] =
                [Preference, Convention, Decision, Fact, Lesson, Episode];
            let next = match self.memory_view.category {
                None => 0,
                Some(now) => ALL.iter().position(|c| *c == now).map_or(0, |i| i + 1),
            };
            self.memory_view.category = ALL.get(next).copied();
            self.memory_view.selected = 0;
            self.load_memory_history().await;
        } else if let Some(memory) = self.selected_memory() {
            let pending = memory.status == MemoryStatus::Pending;
            if keymap::ACCEPT.pressed(&event) && pending {
                self.approve_memory(memory.id).await;
            } else if keymap::REFUSE.pressed(&event) && pending {
                self.forget_memory(memory.id).await;
            } else if keymap::ACCEPT.pressed(&event) || keymap::REFUSE.pressed(&event) {
                self.notify("That memory needs no review");
            } else if keymap::FORGET.pressed(&event) {
                self.confirm = Some(Confirm {
                    question: format!("Forget \"{}\"?", memory.content),
                    loses: "It is deleted for good.".to_string(),
                    verb: "forget",
                    action: Confirmed::ForgetMemory(memory.id),
                });
            }
        }
        Ok(())
    }

    /// The memory under the cursor, if any.
    pub(super) fn selected_memory(&self) -> Option<Memory> {
        visible_memories(&self.memory_view, &self.filter.query)
            .get(self.memory_view.selected)
            .map(|m| (*m).clone())
    }

    async fn approve_memory(&mut self, id: Uuid) {
        let Some(store) = self.memory.clone() else {
            return;
        };
        match store.approve(id).await {
            Ok(Ok(())) => self.notify("Approved: it is recalled from now on"),
            Ok(Err(reason)) => self.memory_view.note = format!("Not approved: {reason}"),
            Err(err) => self.memory_view.note = format!("Could not approve: {err}"),
        }
        self.reload_and_go_on(true).await;
    }

    pub(super) async fn forget_memory(&mut self, id: Uuid) {
        let Some(store) = self.memory.clone() else {
            return;
        };
        let reviewed = self
            .selected_memory()
            .is_some_and(|m| m.id == id && m.status == MemoryStatus::Pending);
        match store.forget(id, "user").await {
            Ok(()) => self.notify("Forgotten"),
            Err(err) => self.memory_view.note = format!("Could not forget: {err}"),
        }
        self.reload_and_go_on(reviewed).await;
    }

    /// Show the change, on the next memory to review after one was `reviewed`.
    async fn reload_and_go_on(&mut self, reviewed: bool) {
        self.reload_memory_rows().await;
        let visible = visible_memories(&self.memory_view, &self.filter.query);
        let pending = |m: &&&Memory| m.status == MemoryStatus::Pending;
        let left = visible.iter().filter(pending).count();
        if reviewed && left > 0 && self.memory_view.selected >= left {
            self.memory_view.selected = left - 1;
            self.load_memory_history().await;
        }
    }
}

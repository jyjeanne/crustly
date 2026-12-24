//! What the list screens share - the filter, the moves, the question before a
//! deletion (docs/tui-redesign.md §7.1) - and the screens made of a list:
//! sessions, skills.

use super::app::App;
use super::events::AppMode;
use super::keymap;
use super::models::Engine;
use crate::db::models::Session;
use crate::db::repository::SessionListOptions;
use crate::llm::tools::skill::SkillListing;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;
use uuid::Uuid;

/// What a list is narrowed to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub query: String,
    /// Letters go to `query`.
    pub typing: bool,
}

/// Whether one of `texts` holds `query`, whatever the case.
pub(super) fn holds(query: &str, texts: &[&str]) -> bool {
    let query = query.trim().to_lowercase();
    let mut texts = texts.iter().map(|text| text.to_lowercase());
    query.is_empty() || texts.any(|text| text.contains(&query))
}

/// A question that must be answered with `y`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    /// Names the item.
    pub question: String,
    /// What is lost, and whether it can be had again.
    pub loses: String,
    pub verb: &'static str,
    pub action: Confirmed,
    /// What `n` does.
    pub no: &'static str,
    /// What `k` does, when there is a way to lose nothing.
    pub keep: Option<(&'static str, Confirmed)>,
}

impl Confirm {
    pub(super) fn new(
        question: impl Into<String>,
        loses: impl Into<String>,
        verb: &'static str,
        action: Confirmed,
    ) -> Self {
        Self {
            question: question.into(),
            loses: loses.into(),
            verb,
            action,
            no: "keep",
            keep: None,
        }
    }
}

/// What `y` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirmed {
    DeleteSession(Uuid),
    ClearSession,
    ForgetMemory(Uuid),
    DeleteOllamaModel(String),
    DeleteGguf(PathBuf),
    /// Delete the unfinished download of a file.
    DeletePartial(String),
    /// Download a file again, from the given address.
    ReplacePartial(String, String),
    /// Load a file that needs more memory than there is.
    LoadGguf(PathBuf),
    StopDownload {
        engine: Engine,
        id: u64,
        /// What is there of it too.
        delete: bool,
    },
    /// Save a value of a setting, both by their place in Settings.
    Setting(usize, usize),
}

/// State of the sessions screen.
#[derive(Debug, Clone, Default)]
pub struct SessionView {
    pub archived: bool,
    /// The new title of the chosen session, while it is typed.
    pub renaming: Option<String>,
    /// Rows read from the database so far, and whether there are more.
    read: usize,
    more: bool,
}

/// Where `event` takes a selection, if it moves it.
pub(super) fn moved(event: &KeyEvent, selected: usize, len: usize) -> Option<usize> {
    const PAGE: usize = 10;
    let last = len.saturating_sub(1);
    let to = match event.code {
        KeyCode::Up => selected.saturating_sub(1),
        KeyCode::Down => selected + 1,
        KeyCode::PageUp => selected.saturating_sub(PAGE),
        KeyCode::PageDown => selected + PAGE,
        KeyCode::Home => 0,
        KeyCode::End => last,
        _ => return None,
    };
    Some(to.min(last))
}

/// Change a one-line `text` as `event` says.
pub(super) fn edit(text: &mut String, event: &KeyEvent) {
    // Characters typed with AltGr come with both modifiers.
    let altgr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    let held = event.modifiers.difference(KeyModifiers::SHIFT);
    match event.code {
        KeyCode::Char(c) if held.is_empty() || held == altgr => text.push(c),
        KeyCode::Backspace => {
            text.pop();
        }
        _ => {}
    }
}

impl App {
    /// The keys of the filter: `/`, then what is typed. Whether `event` was
    /// one of them.
    pub(super) fn filter_key(&mut self, event: &KeyEvent) -> bool {
        if self.filter.typing {
            match event.code {
                KeyCode::Enter => self.filter.typing = false,
                KeyCode::Esc => self.filter = Filter::default(),
                KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                    self.filter.typing = false;
                    return false;
                }
                _ => {
                    edit(&mut self.filter.query, event);
                    self.back_to_the_top();
                }
            }
        } else if keymap::FILTER.pressed(event) {
            self.filter.typing = true;
        } else if keymap::BACK.pressed(event) && !self.filter.query.is_empty() {
            self.filter = Filter::default();
            self.back_to_the_top();
        } else {
            return false;
        }
        true
    }

    /// The list is another one now.
    pub(super) fn back_to_the_top(&mut self) {
        self.selected_session_index = 0;
        self.skills_selected = 0;
        self.mcp.position = Default::default();
        self.models.back_to_the_top();
        self.memory_view.selected = 0;
        self.help.scroll = Some(0);
    }

    /// Answer the question on screen.
    pub(super) async fn handle_confirm_key(&mut self, event: KeyEvent) -> Result<()> {
        let plain = event.modifiers.difference(KeyModifiers::SHIFT).is_empty();
        match event.code {
            KeyCode::Char('y' | 'Y') if plain => {}
            KeyCode::Char('k' | 'K') if plain => {
                let keep = self
                    .confirm
                    .as_mut()
                    .and_then(|confirm| confirm.keep.take());
                let Some((_, action)) = keep else {
                    return Ok(());
                };
                self.confirm = None;
                return self.confirmed(action).await;
            }
            KeyCode::Char('n' | 'N') if plain => {
                self.confirm = None;
                return Ok(());
            }
            KeyCode::Esc => {
                self.confirm = None;
                return Ok(());
            }
            _ => return Ok(()),
        }
        match self.confirm.take() {
            Some(confirm) => self.confirmed(confirm.action).await,
            None => Ok(()),
        }
    }

    async fn confirmed(&mut self, action: Confirmed) -> Result<()> {
        match action {
            Confirmed::DeleteSession(id) => self.delete_session(id).await?,
            Confirmed::ClearSession => self.clear_session().await?,
            Confirmed::ForgetMemory(id) => self.forget_memory(id).await,
            Confirmed::DeleteOllamaModel(model) => self.delete_ollama_model(model),
            Confirmed::DeleteGguf(path) => self.delete_gguf(path),
            Confirmed::DeletePartial(name) => self.delete_partial(name),
            Confirmed::ReplacePartial(name, source) => self.replace_partial(name, source),
            Confirmed::LoadGguf(path) => self.load_gguf(path),
            Confirmed::StopDownload { engine, id, delete } => {
                self.stop_download(engine, id, delete);
            }
            Confirmed::Setting(index, value) => self.save_setting(index, value),
        }
        Ok(())
    }

    /// The sessions the filter leaves.
    pub(super) fn shown_sessions(&self) -> Vec<&Session> {
        let shown = self.sessions.iter().filter(|session| {
            let title = session.title.as_deref().unwrap_or_default();
            let model = session.model.as_deref().unwrap_or_default();
            holds(&self.filter.query, &[title, model])
        });
        shown.collect()
    }

    fn chosen_session(&self) -> Option<&Session> {
        self.shown_sessions()
            .get(self.selected_session_index)
            .copied()
    }

    /// Read the list of sessions again, as far as it was read.
    pub(super) async fn load_sessions(&mut self) -> Result<()> {
        let until = self.session_view.read;
        self.session_view.read = 0;
        self.session_view.more = true;
        self.sessions.clear();
        loop {
            self.load_more_sessions().await?;
            if !self.session_view.more || self.session_view.read >= until {
                break;
            }
        }
        let last = self.shown_sessions().len().saturating_sub(1);
        self.selected_session_index = self.selected_session_index.min(last);
        Ok(())
    }

    /// Read the next page of sessions: at least one more, if there is one.
    async fn load_more_sessions(&mut self) -> Result<()> {
        const PAGE: usize = 100;
        let before = self.sessions.len();
        while self.session_view.more && self.sessions.len() == before {
            let archived = self.session_view.archived;
            let options = SessionListOptions {
                include_archived: archived,
                limit: Some(PAGE),
                offset: self.session_view.read,
            };
            let page = self.session_service.list_sessions(options).await?;
            self.session_view.read += page.len();
            self.session_view.more = page.len() == PAGE;
            let page = page.into_iter();
            self.sessions
                .extend(page.filter(|session| session.archived_at.is_some() == archived));
        }
        Ok(())
    }

    pub(super) async fn handle_sessions_key(&mut self, event: KeyEvent) -> Result<()> {
        if let Some(title) = &mut self.session_view.renaming {
            match event.code {
                KeyCode::Enter => self.rename_chosen_session().await?,
                KeyCode::Esc => self.session_view.renaming = None,
                _ => edit(title, &event),
            }
            return Ok(());
        }
        if self.filter_key(&event) {
            // What matches can be on any page.
            while self.session_view.more && !self.filter.query.is_empty() {
                self.load_more_sessions().await?;
            }
            return Ok(());
        }
        let len = self.shown_sessions().len();
        if let Some(to) = moved(&event, self.selected_session_index, len) {
            self.selected_session_index = to;
            if to + 1 >= len {
                self.load_more_sessions().await?;
            }
            return Ok(());
        }
        if keymap::BACK.pressed(&event) {
            if self.session_view.archived {
                return self.show_archives(false).await;
            }
            return self.switch_mode(AppMode::Chat).await;
        }
        if keymap::ADD.pressed(&event) {
            return self.create_new_session().await;
        }
        if keymap::ARCHIVES.pressed(&event) {
            return self.show_archives(!self.session_view.archived).await;
        }
        let Some(session) = self.chosen_session() else {
            return Ok(());
        };
        let id = session.id;
        let title = session.title.clone().unwrap_or("Untitled".to_string());
        if keymap::OPEN.pressed(&event) {
            if self.session_view.archived {
                self.session_service.unarchive_session(id).await?;
            }
            self.load_session(id).await?;
            self.switch_mode(AppMode::Chat).await?;
        } else if keymap::RENAME.pressed(&event) {
            self.session_view.renaming = Some(title);
        } else if keymap::RESTORE.pressed(&event) && self.session_view.archived {
            self.session_service.unarchive_session(id).await?;
            self.notify("Restored");
            self.load_sessions().await?;
        } else if keymap::REMOVE.pressed(&event) {
            if self.is_at_work(id) {
                self.notify("Wait for that session's answer, or stop it");
            } else if self.session_view.archived {
                self.confirm = Some(Confirm::new(
                    format!("Delete the session \"{title}\"?"),
                    "Its messages are deleted for good.".to_string(),
                    "delete",
                    Confirmed::DeleteSession(id),
                ));
            } else {
                self.archive_session(id).await?;
            }
        }
        Ok(())
    }

    /// Whether the session has a reply or a permission request in progress.
    fn is_at_work(&self, session: Uuid) -> bool {
        self.runs.contains_key(&session)
            || self.processing_session == Some(session)
            || self.approvals.waits_for(session)
    }

    async fn show_archives(&mut self, archived: bool) -> Result<()> {
        self.session_view = SessionView {
            archived,
            ..Default::default()
        };
        self.filter = Filter::default();
        self.selected_session_index = 0;
        self.load_sessions().await
    }

    async fn rename_chosen_session(&mut self) -> Result<()> {
        let title = self.session_view.renaming.take().unwrap_or_default();
        let title = title.trim().to_string();
        let Some(id) = self.chosen_session().map(|session| session.id) else {
            return Ok(());
        };
        if title.is_empty() {
            return Ok(());
        }
        self.session_service
            .update_session_title(id, Some(title.clone()))
            .await?;
        if let Some(session) = self.current_session.as_mut().filter(|s| s.id == id) {
            session.title = Some(title);
        }
        self.load_sessions().await?;
        // The last one changed is the first of the list.
        let place = self.shown_sessions().iter().position(|s| s.id == id);
        self.selected_session_index = place.unwrap_or(0);
        Ok(())
    }

    async fn archive_session(&mut self, id: Uuid) -> Result<()> {
        self.session_service.archive_session(id).await?;
        if self.current_session.as_ref().map(|s| s.id) == Some(id) {
            match self.session_service.get_most_recent_session().await? {
                Some(session) => self.load_session(session.id).await?,
                None => self.create_new_session().await?,
            }
            self.mode = AppMode::Sessions;
        }
        self.notify("Archived. v shows the archives");
        self.load_sessions().await
    }

    async fn delete_session(&mut self, id: Uuid) -> Result<()> {
        // It may have been given work since the question.
        if self.is_at_work(id) {
            self.notify("Wait for that session's answer, or stop it");
            return Ok(());
        }
        self.session_service.delete_session(id).await?;
        self.queues.remove(&id);
        self.notify("Deleted");
        self.load_sessions().await
    }

    /// The skills the filter leaves.
    pub(super) fn shown_skills(&self) -> Vec<&SkillListing> {
        let shown = self.skills_list.iter().filter(|skill| {
            let what = skill.description.as_deref().unwrap_or_default();
            holds(&self.filter.query, &[&skill.name, what])
        });
        shown.collect()
    }

    pub(super) async fn handle_skills_key(&mut self, event: KeyEvent) -> Result<()> {
        if self.filter_key(&event) {
            return Ok(());
        }
        let len = self.shown_skills().len();
        if let Some(to) = moved(&event, self.skills_selected, len) {
            self.skills_selected = to;
        } else if keymap::BACK.pressed(&event) {
            self.switch_mode(AppMode::Chat).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

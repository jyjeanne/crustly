//! What the Plan and Proposal screens share (docs/tui-redesign.md §7.7): the
//! place in a long document, the keys that decide, and the typing delay
//! before one-letter keys do.

use super::app::App;
use super::approvals::TYPING_DELAY;
use super::events::AppMode;
use super::keymap::Key;
use super::layout::Size;
use super::render::list::{render_list, Item, List};
use crate::config::PlanExecMode;
use crate::llm::agent::authorization::{what_asks, Approving};
use crate::plan::{PlanDocument, PlanTask, TaskStatus};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};
use std::cell::Cell;

/// The chosen part of the document, and how far into it the screen starts
/// when it is taller than the screen.
#[derive(Debug, Clone, Default)]
pub struct Position {
    pub selected: usize,
    offset: usize,
    /// As of the last frame.
    hidden: Cell<usize>,
    page: Cell<usize>,
}

impl Position {
    /// Called by the list with the rows of the chosen item that do not fit
    /// and the rows there are. Returns how many to skip.
    pub fn drawn(&self, hidden: usize, page: usize) -> usize {
        self.hidden.set(hidden);
        self.page.set(page);
        self.offset.min(hidden)
    }

    /// Move for `event`: through the chosen item, then to the next.
    pub fn moves(&mut self, event: &KeyEvent, len: usize) -> bool {
        let page = self.page.get().saturating_sub(2).max(1);
        let hidden = self.hidden.get();
        let offset = self.offset.min(hidden);
        let last = len.saturating_sub(1);
        let (selected, offset) = match event.code {
            KeyCode::Down if offset < hidden => (self.selected, offset + 1),
            KeyCode::PageDown if offset < hidden => (self.selected, offset + page),
            KeyCode::Up if offset > 0 => (self.selected, offset - 1),
            KeyCode::PageUp if offset > 0 => (self.selected, offset.saturating_sub(page)),
            KeyCode::Down | KeyCode::PageDown if self.selected < last => (self.selected + 1, 0),
            // From the end of what is above.
            KeyCode::Up | KeyCode::PageUp if self.selected > 0 => (self.selected - 1, usize::MAX),
            KeyCode::Home => (0, 0),
            KeyCode::End => (last, 0),
            KeyCode::Down | KeyCode::PageDown | KeyCode::Up | KeyCode::PageUp => return true,
            _ => return false,
        };
        if selected != self.selected {
            self.hidden.set(0);
        }
        (self.selected, self.offset) = (selected, offset);
        true
    }
}

impl App {
    /// Whether one-letter keys decide by now: what was being typed when the
    /// screen opened was not meant for it.
    pub(super) fn review_armed(&self) -> bool {
        self.review_shown_at
            .is_none_or(|at| at.elapsed() >= TYPING_DELAY)
            && self.approvals.quiet()
    }

    /// A letter typed too early goes to the draft. `event` is then done with.
    pub(super) fn letter_for_the_draft(&mut self, event: &KeyEvent) -> bool {
        let KeyCode::Char(c) = event.code else {
            return false;
        };
        let shift = KeyModifiers::SHIFT;
        if self.review_ready || !event.modifiers.difference(shift).is_empty() {
            return false;
        }
        self.textarea.insert_char(c);
        true
    }

    /// As if `time` had passed without a key.
    #[cfg(test)]
    pub(crate) fn wait(&mut self, time: std::time::Duration) {
        self.approvals.wait(time);
        let back = |at: std::time::Instant| {
            at.checked_sub(time)
                .expect("a clock that has run that long")
        };
        self.review_shown_at = self.review_shown_at.map(back);
    }
}

/// What approving leaves to ask for.
pub(super) fn permission(app: &App, plan: &PlanDocument, approving: Approving) -> Line<'static> {
    let (t, mode) = (&app.theme, app.auto_mode());
    if mode == PlanExecMode::AutoPlan && !plan.lists_files() && approving == Approving::Plan {
        return Line::styled("No file list: writes will ask.", t.fg(t.warning));
    }
    let trusts_some = !app.config.security.allow_bash.is_empty();
    Line::styled(what_asks(approving, &mode, trusts_some), t.muted())
}

/// The keys that decide, dimmed while letters do not answer yet.
pub(super) fn actions(app: &App, keys: &[(Key, &str)]) -> Line<'static> {
    let t = &app.theme;
    let small = Size::of(app.terminal.get()) == Size::Small;
    let mut spans = Vec::new();
    for (key, what) in keys {
        let what = if small { key.short } else { what };
        let style = if app.review_armed() {
            (t.bold(t.accent), t.text())
        } else {
            (t.muted(), t.muted())
        };
        spans.push(Span::styled(key.first(), style.0));
        spans.push(Span::styled(format!(" {what}   "), style.1));
    }
    Line::from(spans)
}

pub(super) fn heading(app: &App, title: &str) -> Line<'static> {
    let t = &app.theme;
    Line::styled(title.to_string(), t.bold(t.text_muted))
}

/// Text of a model, one line for each of its lines.
pub(super) fn prose(app: &App, text: &str) -> Vec<Line<'static>> {
    let lines = text.lines();
    lines
        .map(|line| Line::styled(line.to_string(), app.theme.text()))
        .collect()
}

pub(super) fn section(app: &App, title: &str, entries: &[String]) -> Vec<Line<'static>> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![heading(app, title)];
    let entries = entries.iter();
    lines.extend(entries.map(|entry| Line::styled(format!("- {entry}"), app.theme.text())));
    lines
}

/// Every file the approval covers, with what happens to it.
pub(super) fn files(app: &App, tasks: &[PlanTask]) -> Vec<Line<'static>> {
    let mut files: Vec<String> = Vec::new();
    for file in tasks.iter().flat_map(|task| &task.files) {
        let file = format!("{} {}", file.operation, file.path);
        if !files.contains(&file) {
            files.push(file);
        }
    }
    section(app, "Files", &files)
}

/// A task: folded to its title, unfolded once chosen.
pub(super) fn task_item(app: &App, plan: &PlanDocument, task: &PlanTask) -> Item<'static> {
    let t = &app.theme;
    let color = match task.status {
        TaskStatus::Completed => t.success,
        TaskStatus::Failed => t.danger,
        TaskStatus::InProgress | TaskStatus::Blocked(_) => t.warning,
        TaskStatus::Pending | TaskStatus::Skipped => t.text_muted,
    };
    let mut title = vec![
        Span::styled(format!("{} ", task.status.icon()), t.fg(color)),
        Span::styled(format!("{}. ", task.order), t.muted()),
        Span::styled(task.title.clone(), t.text()),
    ];
    if let TaskStatus::Blocked(why) = &task.status {
        title.push(Span::styled(format!("  blocked: {why}"), t.fg(t.warning)));
    }
    let mut body = prose(app, &task.description);
    body.extend(files(app, std::slice::from_ref(task)));
    let after = task.dependencies.iter().filter_map(|id| {
        let other = plan.tasks.iter().find(|other| other.id == *id)?;
        Some(format!("{}. {}", other.order, other.title))
    });
    let after: Vec<String> = after.collect();
    body.extend(section(app, "After", &after));
    body.extend(section(app, "Accepted when", &task.acceptance_criteria));
    if let Some(notes) = &task.notes {
        body.push(Line::styled(notes.clone(), t.muted()));
    }
    Item {
        group: Some("Tasks".to_string()),
        lines: vec![Line::from(title)],
        body,
    }
}

/// The document under review: an overview, then its tasks.
pub(super) fn render(
    f: &mut Frame,
    app: &App,
    area: Rect,
    position: &Position,
    items: Vec<Item<'_>>,
    foot: Vec<Line<'static>>,
) {
    debug_assert!(matches!(app.mode, AppMode::Plan | AppMode::Proposal));
    let mut rows = vec![Line::default()];
    rows.extend(foot);
    let list = List {
        selected: position.selected.min(items.len().saturating_sub(1)),
        items,
        position: Some(position),
        foot: rows,
        ..Default::default()
    };
    render_list(f, app, area, list);
}

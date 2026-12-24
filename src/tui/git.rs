//! `/git`: checkpoints, undo and commits in the TUI
//! (docs/git-checkpoints.md §11). The work is done by `crate::git`; here are
//! the commands, the reviews and what comes back from the background.

use super::app::App;
use super::events::{AppMode, TuiEvent};
use super::keymap;
use super::project::TextView;
use super::text::visible;
use super::theme::Theme;
use crate::git::message::Message;
use crate::git::plan::{CommitClass, CommitPlan, CommitResult};
use crate::git::report::find_checkpoint;
use crate::git::revert::RevertPreview;
use crate::git::undo::UndoPreview;
use crate::git::GitService;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

/// Starts the edited message of the commit under review.
const MESSAGE: &str = "/git message";

const USAGE: &str = "`/git`: what Crustly changed\n\
    `/git diff`: the diff of its changes only\n\
    `/git checkpoint [label]`: a checkpoint now\n\
    `/git checkpoints`: the list\n\
    `/git undo [id]`: take back the last task, or everything since a checkpoint\n\
    `/git commit [--preview]`: commit its changes, after a review\n\
    `/git revert <commit>`: take back a commit made here";

/// What is waiting for the user's decision.
#[derive(Debug, Clone)]
pub struct GitReview {
    kind: Kind,
    cursor: usize,
    scroll: Cell<usize>,
    /// Said below the review.
    hint: Option<String>,
    /// The last character typed selected a file.
    selecting: bool,
}

#[derive(Debug, Clone)]
enum Kind {
    Undo {
        preview: UndoPreview,
        selected: BTreeSet<String>,
    },
    Commit(Box<CommitReview>),
    Revert(Box<RevertPreview>),
}

#[derive(Debug, Clone)]
struct CommitReview {
    plan: CommitPlan,
    /// `None` while the model writes it.
    message: Option<Message>,
    /// The request for a message that is awaited; older answers are dropped.
    asked: Uuid,
    /// Commit nothing.
    preview: bool,
    show_diff: bool,
}

/// What a background git task tells the event loop.
#[derive(Debug, Clone)]
pub enum GitEvent {
    Said(String),
    /// The message of the review that asked for it, and why it is not the
    /// model's.
    Message(Uuid, Message, Option<String>),
    /// The commit was not made: something changed since its review.
    Changed(Box<CommitPlan>, Message),
    /// These files changed under the model.
    Files(Vec<PathBuf>),
}

impl GitReview {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            cursor: 0,
            scroll: Cell::new(0),
            hint: None,
            selecting: false,
        }
    }

    fn rows(&self) -> usize {
        match &self.kind {
            Kind::Undo { preview, .. } => preview.items.len(),
            Kind::Commit(review) => review.plan.files.len(),
            Kind::Revert(_) => 0,
        }
    }

    /// Select the row under the cursor, or not.
    fn toggle(&mut self) {
        match &mut self.kind {
            Kind::Undo { preview, selected } => {
                let Some(item) = preview.items.get(self.cursor) else {
                    return;
                };
                if !item.can_be_undone() {
                    self.hint = Some("This one cannot be undone.".to_string());
                } else if !selected.remove(&item.path) {
                    selected.insert(item.path.clone());
                }
            }
            Kind::Commit(review) => {
                if let Some(file) = review.plan.files.get_mut(self.cursor) {
                    file.selected = !file.selected;
                    // The user's lines go with it: they are shown (GIT-39).
                    if file.selected && matches!(file.class, CommitClass::Excluded(_)) {
                        review.show_diff = true;
                    }
                }
            }
            Kind::Revert(_) => {}
        }
    }
}

impl App {
    /// `/git ...`.
    pub(super) async fn git_command(&mut self, command: &str) -> Result<()> {
        let Some(git) = self.agent_service.git().cloned() else {
            self.say("Git support is off.");
            return Ok(());
        };
        let Some(session) = self.current_session.as_ref().map(|s| s.id) else {
            return Ok(());
        };
        if let Some(text) = command.strip_prefix(MESSAGE) {
            return self.edited_message(text).await;
        }
        let args = command["/git".len()..].trim();
        let (operation, rest) = args
            .split_once(char::is_whitespace)
            .map_or((args, ""), |(operation, rest)| (operation, rest.trim()));
        let done = match operation {
            "" | "status" => self.git_status(&git, session).await,
            "diff" => self.git_diff(&git, session).await,
            "checkpoint" => self.git_checkpoint(&git, session, rest).await,
            "checkpoints" => self.git_checkpoints(&git).await,
            "undo" | "rollback" => self.git_undo(&git, session, rest).await,
            "commit" => self.git_commit(&git, session, rest).await,
            "revert" => self.git_revert(&git, rest).await,
            _ => {
                self.say(USAGE);
                Ok(())
            }
        };
        if let Err(e) = done {
            self.show_error(format!("/git: {e:#}"));
        }
        Ok(())
    }

    async fn git_status(&mut self, git: &GitService, session: Uuid) -> Result<()> {
        let status = git.status(Some(session)).await?;
        self.say(format!("```text\n{}\n```", printable(&status.to_string())));
        Ok(())
    }

    async fn git_diff(&mut self, git: &GitService, session: Uuid) -> Result<()> {
        let diff = git.diff(session).await?;
        if diff.is_empty() {
            self.say("Crustly has no uncommitted changes in this session.");
            return Ok(());
        }
        self.text_view = TextView::new("Crustly's changes", printable(&diff));
        self.switch_mode(AppMode::ProjectText).await
    }

    async fn git_checkpoint(
        &mut self,
        git: &Arc<GitService>,
        session: Uuid,
        label: &str,
    ) -> Result<()> {
        let checkpoint = git.checkpoint(session, label).await?;
        let mut text = format!(
            "Checkpoint {} taken: {}.",
            crate::git::report::short_id(&checkpoint.id),
            checkpoint.label
        );
        if !checkpoint.missing.is_empty() {
            let missing = checkpoint.missing.join("\n  ");
            text.push_str(&format!("\nNot in it:\n  {}", printable(&missing)));
        }
        self.say(text);
        Ok(())
    }

    async fn git_checkpoints(&mut self, git: &GitService) -> Result<()> {
        let all = git.checkpoints().await?;
        if all.is_empty() {
            self.say("No checkpoint yet. One is taken before a task's first change.");
            return Ok(());
        }
        let lines: Vec<String> = all.iter().map(|c| printable(&c.line())).collect();
        self.say(format!(
            "```text\n{}\n```\n`/git undo <id>` goes back to before a checkpoint's task.",
            lines.join("\n")
        ));
        Ok(())
    }

    async fn git_undo(&mut self, git: &GitService, session: Uuid, id: &str) -> Result<()> {
        let to = match id {
            "" => None,
            id => Some(find_checkpoint(&git.checkpoints().await?, id)?),
        };
        let Some(preview) = git.undo_preview(session, to).await? else {
            self.say("Nothing to undo.");
            return Ok(());
        };
        let selected = preview.selected(false);
        self.review_git(Kind::Undo { preview, selected }).await
    }

    async fn git_commit(&mut self, git: &GitService, session: Uuid, args: &str) -> Result<()> {
        let preview = match args {
            "" => false,
            "--preview" => true,
            _ => {
                self.say(USAGE);
                return Ok(());
            }
        };
        let plan = git
            .commit_plan(session, None, self.agent_service.verdict().await)
            .await?;
        let Some(plan) = plan else {
            self.say("Nothing to commit: Crustly has no uncommitted changes in this session.");
            return Ok(());
        };
        let asked = Uuid::new_v4();
        let review = CommitReview {
            plan,
            message: None,
            asked,
            preview,
            show_diff: false,
        };
        self.review_git(Kind::Commit(Box::new(review))).await?;
        self.ask_for_message();
        Ok(())
    }

    async fn git_revert(&mut self, git: &GitService, commit: &str) -> Result<()> {
        if commit.is_empty() {
            self.say(USAGE);
            return Ok(());
        }
        let preview = git.revert_preview(commit).await?;
        self.review_git(Kind::Revert(Box::new(preview))).await
    }

    async fn review_git(&mut self, kind: Kind) -> Result<()> {
        self.git_review = Some(GitReview::new(kind));
        self.switch_mode(AppMode::GitReview).await
    }

    /// Have the model write the message of the commit under review.
    fn ask_for_message(&mut self) {
        let Some(GitReview {
            kind: Kind::Commit(review),
            hint,
            ..
        }) = &mut self.git_review
        else {
            return;
        };
        // What will not be committed is not sent anywhere either.
        if review.plan.refusal().is_some() || review.plan.selected().next().is_none() {
            return;
        }
        *hint = None;
        review.message = None;
        review.asked = Uuid::new_v4();
        let (asked, plan) = (review.asked, review.plan.clone());
        let (agent, sender) = (self.agent_service.clone(), self.event_sender());
        tokio::spawn(async move {
            let (message, why) = agent.commit_message(&plan).await;
            let _ = sender.send(TuiEvent::Git(GitEvent::Message(asked, message, why)));
        });
    }

    async fn edited_message(&mut self, text: &str) -> Result<()> {
        let Some(GitReview {
            kind: Kind::Commit(review),
            hint,
            ..
        }) = &mut self.git_review
        else {
            self.say("There is no commit under review. `/git commit` starts one.");
            return Ok(());
        };
        match Message::typed(text) {
            Some(message) => {
                review.message = Some(message);
                review.asked = Uuid::new_v4();
                *hint = None;
            }
            None => *hint = Some("The message was empty and is kept as it was.".to_string()),
        }
        self.switch_mode(AppMode::GitReview).await
    }

    pub(super) async fn git_event(&mut self, event: GitEvent) -> Result<()> {
        match event {
            GitEvent::Said(text) => {
                self.say(text);
                // A commit or a revert may be the first on a new branch.
                self.refresh_branch();
            }
            GitEvent::Files(files) => self.agent_service.files_changed(&files),
            GitEvent::Message(asked, message, why) => {
                if let Some(GitReview {
                    kind: Kind::Commit(review),
                    hint,
                    ..
                }) = &mut self.git_review
                {
                    if review.asked == asked && review.message.is_none() {
                        review.message = Some(message);
                        *hint = why.map(|why| format!("This message is not the model's: {why}"));
                    }
                }
            }
            GitEvent::Changed(plan, message) => {
                let mut review = GitReview::new(Kind::Commit(Box::new(CommitReview {
                    plan: *plan,
                    message: Some(message),
                    asked: Uuid::new_v4(),
                    preview: false,
                    show_diff: false,
                })));
                review.hint = Some(
                    "Something changed since the last review, so nothing was committed. This is \
                     how it is now."
                        .to_string(),
                );
                self.git_review = Some(review);
                if self.mode == AppMode::Chat && self.input_is_blank() {
                    self.switch_mode(AppMode::GitReview).await?;
                } else {
                    self.say("The commit needs another look: `/git commit`.");
                }
            }
        }
        Ok(())
    }

    /// Keys of the reviews.
    pub(super) async fn handle_git_key(&mut self, event: KeyEvent) -> Result<()> {
        if self.git_review.is_none() {
            return self.switch_mode(AppMode::Chat).await;
        }
        if keymap::BACK.pressed(&event) {
            self.git_review = None;
            return self.switch_mode(AppMode::Chat).await;
        }
        // The review can open by itself, while the user types. After a file
        // was selected, another one can be at once; letters still wait.
        let select = keymap::SELECT_FILE.pressed(&event);
        let selecting = self.git_review.as_ref().is_some_and(|r| r.selecting);
        let for_the_draft = !(select && selecting) && self.letter_for_the_draft(&event);
        let Some(review) = &mut self.git_review else {
            return Ok(());
        };
        if matches!(event.code, KeyCode::Char(_)) {
            review.selecting = select && !for_the_draft;
        }
        if for_the_draft {
            return Ok(());
        }
        let last = review.rows().saturating_sub(1);
        match event.code {
            KeyCode::Up => review.cursor = review.cursor.saturating_sub(1),
            KeyCode::Down => review.cursor = (review.cursor + 1).min(last),
            KeyCode::PageUp => review.scroll.set(review.scroll.get().saturating_sub(10)),
            KeyCode::PageDown => review.scroll.set(review.scroll.get() + 10),
            _ if select => review.toggle(),
            _ => return self.decide_git(event).await,
        }
        Ok(())
    }

    async fn decide_git(&mut self, event: KeyEvent) -> Result<()> {
        let Some(review) = &mut self.git_review else {
            return Ok(());
        };
        let enter = keymap::OPEN.pressed(&event);
        match &mut review.kind {
            Kind::Undo { preview, selected } => {
                let conflicts = preview.conflicts().next().is_some();
                let partial = keymap::UNDO_PART.pressed(&event);
                match () {
                    () if enter && conflicts => {
                        review.hint = Some(
                            "Some files cannot be undone. Press p to undo the selected ones only."
                                .to_string(),
                        );
                    }
                    () if enter || partial => {
                        if selected.is_empty() {
                            review.hint = Some("No file is selected.".to_string());
                            return Ok(());
                        }
                        let (preview, selected) = (preview.clone(), selected.clone());
                        return self.undo_now(preview, selected, partial).await;
                    }
                    _ => {}
                }
            }
            Kind::Commit(commit) => match () {
                () if keymap::SHOW_DIFF.pressed(&event) => commit.show_diff = !commit.show_diff,
                () if keymap::OTHER_MESSAGE.pressed(&event) => self.ask_for_message(),
                () if keymap::EDIT_MESSAGE.pressed(&event) => {
                    let text = commit.message.as_ref().map(Message::text);
                    let text = text.unwrap_or_default();
                    // An answer on its way must not replace what is typed.
                    commit.asked = Uuid::new_v4();
                    self.switch_mode(AppMode::Chat).await?;
                    self.prefill(&format!("{MESSAGE}\n{}", text.trim_end()));
                    self.notify("Edit the message, then press Enter");
                }
                () if !commit.preview && (enter || keymap::CONFIRM_COMMIT.pressed(&event)) => {
                    let refusal = commit.plan.refusal();
                    let hint = match &commit.message {
                        _ if refusal.is_some() => "This cannot be committed.",
                        _ if commit.plan.selected().next().is_none() => "No file is selected.",
                        None => "There is no message yet. Press e to write one.",
                        Some(message) if message.is_breaking() && enter => {
                            "The message announces a BREAKING CHANGE. Press y to confirm."
                        }
                        Some(message) => {
                            let (plan, message) = (commit.plan.clone(), message.clone());
                            return self.commit_now(plan, message).await;
                        }
                    };
                    review.hint = Some(hint.to_string());
                }
                _ => {}
            },
            Kind::Revert(preview) => {
                if enter {
                    let preview = (**preview).clone();
                    return self.revert_now(preview).await;
                }
            }
        }
        Ok(())
    }

    async fn close_git_review(&mut self) -> Result<Option<(Arc<GitService>, Uuid)>> {
        self.git_review = None;
        self.switch_mode(AppMode::Chat).await?;
        let session = self.current_session.as_ref().map(|s| s.id);
        Ok(self.agent_service.git().cloned().zip(session))
    }

    async fn undo_now(
        &mut self,
        preview: UndoPreview,
        selected: BTreeSet<String>,
        partial: bool,
    ) -> Result<()> {
        let Some((git, _)) = self.close_git_review().await? else {
            return Ok(());
        };
        match git.undo(&preview, &selected, partial).await {
            Ok(report) => {
                self.agent_service.files_changed(&report.files);
                self.say(report.to_string());
            }
            Err(e) => self.show_error(format!("/git undo: {e:#}")),
        }
        Ok(())
    }

    /// Hooks may take minutes: in the background.
    async fn commit_now(&mut self, plan: CommitPlan, message: Message) -> Result<()> {
        let Some((git, _)) = self.close_git_review().await? else {
            return Ok(());
        };
        self.notify("Committing…");
        let sender = self.event_sender();
        tokio::spawn(async move {
            // The approval is of what was on screen.
            let approved = plan.hash(&message);
            let event = match git.commit(&plan, &message, &approved).await {
                Ok(CommitResult::Changed(now)) => GitEvent::Changed(now, message),
                Ok(result) => GitEvent::Said(told(&result)),
                Err(e) => GitEvent::Said(format!("! /git commit: {e:#}")),
            };
            let _ = sender.send(TuiEvent::Git(event));
        });
        Ok(())
    }

    async fn revert_now(&mut self, preview: RevertPreview) -> Result<()> {
        let Some((git, session)) = self.close_git_review().await? else {
            return Ok(());
        };
        self.notify("Reverting…");
        let sender = self.event_sender();
        tokio::spawn(async move {
            let text = match git.revert(session, preview).await {
                Ok((result, files)) => {
                    let _ = sender.send(TuiEvent::Git(GitEvent::Files(files)));
                    told(&result)
                }
                Err(e) => format!("! /git revert: {e:#}"),
            };
            let _ = sender.send(TuiEvent::Git(GitEvent::Said(text)));
        });
        Ok(())
    }

    /// Offer to commit what a task changed, or do it (`[git.commit] mode`).
    pub(super) fn offer_commit(&self, session: Uuid) {
        let (agent, sender) = (self.agent_service.clone(), self.event_sender());
        tokio::spawn(async move {
            if let Some(text) = agent.after_task(session, agent.verdict().await).await {
                let _ = sender.send(TuiEvent::Git(GitEvent::Said(text)));
            }
        });
    }

    /// Clean up old checkpoints, and say what a killed process left.
    pub(super) fn start_git(&self) {
        let Some(git) = self.agent_service.git().cloned() else {
            return;
        };
        let sender = self.event_sender();
        tokio::spawn(async move {
            match git.startup().await {
                Ok(reports) => {
                    for report in reports {
                        let _ = sender.send(TuiEvent::Git(GitEvent::Said(printable(&report))));
                    }
                }
                Err(e) => tracing::warn!("Could not look after the checkpoints: {e:#}"),
            }
        });
    }
}

fn told(result: &CommitResult) -> String {
    match result {
        CommitResult::Done(report) => format!("✓ {report}"),
        CommitResult::Changed(_) => "Something changed meanwhile: nothing was committed.".into(),
        CommitResult::Refused(why) => format!("! Not committed: {why}"),
        CommitResult::Failed(output) => format!("! Not committed:\n```text\n{output}\n```"),
    }
}

/// File contents and names must not drive the terminal, nor hide anything.
fn printable(text: &str) -> String {
    visible(text)
}

/// The name of the review on screen.
pub(super) fn title(app: &App) -> &'static str {
    match app.git_review.as_ref().map(|review| &review.kind) {
        Some(Kind::Undo { .. }) => "Undo",
        Some(Kind::Commit(_)) => "Commit",
        Some(Kind::Revert(_)) => "Revert",
        None => "Git",
    }
}

pub(super) fn render_git(f: &mut Frame, app: &App, area: Rect) {
    let Some(review) = &app.git_review else {
        return;
    };
    let t = &app.theme;
    let lines = match &review.kind {
        Kind::Undo { .. } => undo_lines(t, review),
        Kind::Commit(_) => commit_lines(t, review),
        Kind::Revert(_) => revert_lines(t, review),
    };
    let paragraph = Paragraph::new(lines)
        .style(t.text())
        .wrap(Wrap { trim: false });
    let max = paragraph
        .line_count(area.width)
        .saturating_sub(area.height as usize);
    review.scroll.set(review.scroll.get().min(max));
    let scroll = u16::try_from(review.scroll.get()).unwrap_or(u16::MAX);
    f.render_widget(paragraph.scroll((scroll, 0)), area);
}

fn row(t: &Theme, text: String, at_cursor: bool, style: Style) -> Line<'static> {
    let mark = if at_cursor { "▶ " } else { "  " };
    let line = Line::styled(format!("{mark}{text}"), style);
    if at_cursor {
        line.style(t.bold(style.fg.unwrap_or(t.text)))
    } else {
        line
    }
}

fn end(t: &Theme, lines: &mut Vec<Line<'static>>, review: &GitReview, help: &'static str) {
    lines.push(Line::default());
    if let Some(hint) = &review.hint {
        lines.push(Line::styled(printable(hint), t.fg(t.warning)));
    }
    lines.push(Line::styled(help, t.fg(t.accent)));
}

fn undo_lines(t: &Theme, review: &GitReview) -> Vec<Line<'static>> {
    let Kind::Undo { preview, selected } = &review.kind else {
        return Vec::new();
    };
    let count = preview.checkpoints.len();
    let mut lines = vec![Line::from(if count > 1 {
        format!(
            "{count} tasks, back to before: {}",
            printable(&preview.label)
        )
    } else {
        format!("Task: {}", printable(&preview.label))
    })];
    if let Some(moved) = &preview.head_moved {
        let text = format!("! HEAD moved since: {moved}. It stays where it is.");
        lines.push(Line::styled(text, t.fg(t.warning)));
    }
    lines.push(Line::from(""));
    for (i, item) in preview.items.iter().enumerate() {
        let (mark, color) = match item.can_be_undone() {
            _ if selected.contains(&item.path) => ("[x]", t.text()),
            true => ("[ ]", t.muted()),
            false => (" ! ", t.fg(t.warning)),
        };
        lines.push(row(
            t,
            format!("{mark} {}", item.describe()),
            i == review.cursor,
            color,
        ));
    }
    if !preview.committed.is_empty() {
        let names = printable(&preview.committed.join(", "));
        let text = format!("Already committed, so left alone (`/git revert`): {names}");
        lines.push(Line::styled(text, t.muted()));
    }
    let help = if preview.conflicts().next().is_some() {
        "[p] Undo the selected files only   [Space] Select   [Esc] Cancel"
    } else {
        "[Enter] Undo   [Space] Select   [Esc] Cancel"
    };
    end(t, &mut lines, review, help);
    lines
}

fn commit_lines(t: &Theme, review: &GitReview) -> Vec<Line<'static>> {
    let Kind::Commit(commit) = &review.kind else {
        return Vec::new();
    };
    let plan = &commit.plan;
    let text = plan.to_string();
    let mut text = text.lines();
    let mut lines = vec![Line::from(text.next().unwrap_or_default().to_string())];
    lines.push(Line::from(""));
    match &commit.message {
        Some(message) => {
            for (i, line) in message.text().trim_end().lines().enumerate() {
                let style = if i == 0 { t.bold(t.text) } else { t.text() };
                let style = Theme::verbatim(style);
                lines.push(Line::styled(format!("  {}", printable(line)), style));
            }
        }
        None if plan.refusal().is_none() => {
            lines.push(Line::styled("  The model writes the message…", t.muted()));
        }
        None => {}
    }
    lines.push(Line::from(""));
    for (i, file) in plan.files.iter().enumerate() {
        let color = match (file.selected, file.class) {
            (true, CommitClass::Excluded(_)) => t.fg(t.warning),
            (true, _) => t.text(),
            (false, _) => t.muted(),
        };
        lines.push(row(t, printable(&file.line()), i == review.cursor, color));
    }
    if !plan.hooks.is_empty() {
        let names: Vec<&str> = plan.hooks.keys().map(String::as_str).collect();
        lines.push(Line::from(""));
        lines.push(Line::from(format!(
            "Hooks that may run: {}",
            names.join(", ")
        )));
    }
    lines.push(Line::from(""));
    if let Some(why) = plan.refusal() {
        for line in format!("✗ Cannot be committed: {why}").lines() {
            lines.push(Line::styled(printable(line), t.fg(t.danger)));
        }
    }
    for warning in plan.warnings(commit.message.as_ref()) {
        lines.push(Line::styled(
            format!("! {}", printable(&warning)),
            t.fg(t.warning),
        ));
    }
    if let Some(file) = plan.files.get(review.cursor).filter(|_| commit.show_diff) {
        lines.push(Line::from(""));
        if let CommitClass::Excluded(why) = file.class {
            let text = format!("Includes your changes: this file {why}");
            lines.push(Line::styled(text, t.fg(t.warning)));
        }
        if file.diff.is_empty() {
            lines.push(Line::from("(no text to show)"));
        }
        for line in printable(&file.diff).lines() {
            let color = match line.chars().next() {
                Some('+') => t.fg(t.success),
                Some('-') => t.fg(t.danger),
                Some('@') => t.fg(t.accent_soft),
                _ => t.text(),
            };
            lines.push(Line::styled(line.to_string(), Theme::verbatim(color)));
        }
    }
    let help = if commit.preview {
        "[Space] Select   [d] Diff   [r] Another message   [PgUp/PgDn] Scroll   [Esc] Close"
    } else {
        "[Enter] Commit   [e] Edit message   [Space] Select   [d] Diff   [r] Another message   \
         [PgUp/PgDn] Scroll   [Esc] Cancel"
    };
    end(t, &mut lines, review, help);
    lines
}

fn revert_lines(t: &Theme, review: &GitReview) -> Vec<Line<'static>> {
    let Kind::Revert(preview) = &review.kind else {
        return Vec::new();
    };
    let text = printable(&preview.to_string());
    let mut lines: Vec<Line> = text.lines().map(|l| Line::from(l.to_string())).collect();
    end(
        t,
        &mut lines,
        review,
        "[Enter] Write these files and commit   [Esc] Cancel",
    );
    lines
}

#[cfg(test)]
mod tests;

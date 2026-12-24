//! Approval requests: a queue whose first request is shown in the dock, over
//! whatever screen is open (docs/tui-redesign.md §6, ADR 0015).
//!
//! It is not an [`AppMode`]: a change of screen can neither hide a request
//! nor be undone by its answer. Whether a call asks at all is decided in
//! `llm::agent::authorization`, never here.

use super::app::App;
use super::events::{keys, AppMode, ToolApprovalRequest, ToolApprovalResponse};
use super::keymap;
use super::render::tools::counts;
use super::text::{cut, visible, wrap};
use super::theme::Theme;
use crate::llm::tools::edit;
use crate::llm::tools::file_change::{diff_lines, DiffKind, DiffLine};
use crate::llm::tools::sandbox::check_path;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
    Frame,
};
use serde_json::Value;
use std::cell::Cell;
use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Letters answer only once the request has been on screen this long, and no
/// key was pressed for as long: what is typed when it appears was meant for
/// something else.
/// Tests move the clock themselves ([`ApprovalQueue::wait`]): on a slow
/// machine more than the real delay can pass between two keys.
pub(super) const TYPING_DELAY: Duration =
    Duration::from_millis(if cfg!(test) { 10_000 } else { 500 });

/// A request nobody answers is denied after this long on screen.
const TIMEOUT: Duration = Duration::from_secs(300);

/// Borders, the tool, its subject, the keys.
const MIN_CARD_HEIGHT: u16 = 5;

/// How much of the request the last frame showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Shown {
    #[default]
    Nothing,
    /// The card says more lines are in the details.
    Part,
    All,
}

/// The requests waiting for the user, oldest first.
#[derive(Default)]
pub struct ApprovalQueue {
    waiting: VecDeque<ToolApprovalRequest>,
    /// When the first one came on screen.
    shown_at: Option<Instant>,
    last_input: Option<Instant>,
    shown: Cell<Shown>,
    /// The first request fills the screen.
    details: bool,
    json: bool,
    scroll: usize,
    max_scroll: Cell<usize>,
    /// Rows of the details on screen.
    page: Cell<usize>,
}

impl ApprovalQueue {
    pub fn front(&self) -> Option<&ToolApprovalRequest> {
        self.waiting.front()
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn shows_details(&self) -> bool {
        self.details && !self.is_empty()
    }

    fn push(&mut self, request: ToolApprovalRequest) {
        self.waiting.push_back(request);
        if self.waiting.len() == 1 {
            self.next_shown();
        }
    }

    fn next_shown(&mut self) {
        self.shown_at = (!self.is_empty()).then(Instant::now);
        self.shown.set(Shown::Nothing);
        self.details = false;
        self.json = false;
        self.scroll = 0;
    }

    /// Remove the requests `gone` holds for.
    fn remove(&mut self, gone: impl Fn(&ToolApprovalRequest) -> bool) -> Vec<ToolApprovalRequest> {
        let first = self.front().map(|r| r.request_id);
        let (removed, kept): (Vec<_>, Vec<_>) =
            self.waiting.drain(..).partition(|request| gone(request));
        self.waiting = kept.into();
        if self.front().map(|r| r.request_id) != first {
            self.next_shown();
        }
        removed
    }

    /// Whether letters answer by now.
    fn armed(&self) -> bool {
        self.quiet()
            && self.shown_at.is_some_and(|at| at.elapsed() >= TYPING_DELAY)
            && !self.is_empty()
    }

    /// Whether no key was pressed for a while.
    pub(super) fn quiet(&self) -> bool {
        self.last_input
            .is_none_or(|at| at.elapsed() >= TYPING_DELAY)
    }

    pub(crate) fn waits_for(&self, session: Uuid) -> bool {
        self.waiting
            .iter()
            .any(|request| request.requester.session_id == session)
    }

    pub(super) fn note_input(&mut self) {
        self.last_input = Some(Instant::now());
    }

    fn time_left(&self) -> Duration {
        TIMEOUT.saturating_sub(self.shown_at.map_or(Duration::ZERO, |at| at.elapsed()))
    }

    /// As if `time` had passed without a key.
    #[cfg(test)]
    pub(crate) fn wait(&mut self, time: Duration) {
        for at in [&mut self.shown_at, &mut self.last_input] {
            *at = at.map(|at| {
                at.checked_sub(time)
                    .expect("a clock that has run that long")
            });
        }
    }
}

fn send(request: &ToolApprovalRequest, approved: bool, reason: Option<&str>) {
    // The run may be gone; then there is nobody to tell.
    let _ = request.response_tx.send(ToolApprovalResponse {
        request_id: request.request_id,
        approved,
        reason: reason.map(str::to_string),
    });
}

impl App {
    pub(super) fn handle_approval_requested(&mut self, mut request: ToolApprovalRequest) {
        request.diff = written(&request, &self.working_directory);
        self.approvals.push(request);
    }

    /// Answer the request on screen.
    fn answer_approval(&mut self, approved: bool, reason: Option<&str>) {
        if let Some(request) = self.approvals.waiting.pop_front() {
            send(&request, approved, reason);
            let own_call = request.requester.agent.is_none()
                && self.current_session.as_ref().map(|s| s.id)
                    == Some(request.requester.session_id);
            if let Some(reply) = self.live_reply.as_mut().filter(|_| approved && own_call) {
                reply.allowed();
            }
            self.approvals.next_shown();
        }
    }

    /// Deny what the run of `session` asks for. Cancel that run first, so
    /// that the refusal does not start another round.
    pub(super) fn deny_approvals_of(&mut self, session: Uuid) {
        for request in self.approvals.remove(|r| r.requester.session_id == session) {
            send(&request, false, Some("The user cancelled the request"));
        }
    }

    /// Drop the requests of runs that ended, and deny the one nobody answers.
    pub(super) fn expire_approvals(&mut self) {
        self.approvals.remove(|r| r.response_tx.is_closed());
        let Some(request) = self.approvals.front() else {
            return;
        };
        if self.approvals.time_left().is_zero() {
            tracing::warn!("Approval request {} timed out", request.request_id);
            self.error_message = Some(format!(
                "{} was denied: no answer for 5 minutes",
                request.tool_name
            ));
            self.answer_approval(false, Some("Approval request timed out after 5 minutes"));
        }
    }

    /// A key while a request is on screen.
    pub(super) async fn handle_approval_key(&mut self, event: KeyEvent) -> Result<()> {
        let armed = self.approvals.armed();
        self.approvals.note_input();
        let details = self.approvals.details;

        if keys::is_cancel(&event) {
            if details {
                self.approvals.details = false;
            } else {
                self.answer_approval(false, Some("User denied permission"));
            }
            return Ok(());
        }
        if keymap::HELP.pressed(&event) {
            self.approvals.details = false;
            return self.toggle_help().await;
        }
        if keymap::MODE.pressed(&event) {
            // For the next call, not for this one.
            self.cycle_auto_mode();
            return Ok(());
        }
        // A page never skips a row.
        let page = self.approvals.page.get().clamp(1, 10) as isize;
        let step = match event.code {
            KeyCode::PageUp => Some(-page),
            KeyCode::PageDown => Some(page),
            KeyCode::Up if details => Some(-1),
            KeyCode::Down if details => Some(1),
            _ => None,
        };
        if let Some(step) = step {
            if details {
                self.approvals.scroll = self
                    .approvals
                    .scroll
                    .saturating_add_signed(step)
                    .min(self.approvals.max_scroll.get());
                return Ok(());
            }
            return self.handle_mode_key(event).await;
        }

        let letter = match event.code {
            KeyCode::Char(c) if event.modifiers.difference(KeyModifiers::SHIFT).is_empty() => {
                Some(c.to_ascii_lowercase())
            }
            _ => None,
        };
        let Some(request) = self.approvals.front() else {
            return Ok(());
        };
        let (session, outside) = (
            request.requester.session_id,
            request.outside_proposal.is_some(),
        );
        match letter.filter(|_| armed) {
            Some('y' | 'a') => match self.approvals.shown.get() {
                Shown::All => self.answer_approval(true, None),
                // Not what the user has not seen.
                Shown::Part if details => {
                    let max = self.approvals.max_scroll.get();
                    self.approvals.scroll = (self.approvals.scroll + 5).min(max);
                }
                Shown::Part => self.approvals.details = true,
                Shown::Nothing => {}
            },
            Some('n' | 'd') => self.answer_approval(false, Some("User denied permission")),
            Some('v') => {
                self.approvals.details = !details;
                self.approvals.scroll = 0;
            }
            Some('j') if details => {
                self.approvals.json = !self.approvals.json;
                self.approvals.scroll = 0;
            }
            Some('r') if outside => {
                self.stop_and_revise(session);
                self.deny_approvals_of(session);
            }
            _ => self.type_beside_approval(event).await?,
        }
        Ok(())
    }

    /// What is typed while a request is up goes where it would have gone,
    /// as text: it sends nothing and opens nothing.
    async fn type_beside_approval(&mut self, event: KeyEvent) -> Result<()> {
        match self.mode {
            AppMode::Chat if keys::is_submit(&event) => {}
            AppMode::Chat => self.handle_chat_key(event).await?,
            _ if self.takes_text()
                && matches!(event.code, KeyCode::Char(_) | KeyCode::Backspace)
                && event.modifiers.difference(KeyModifiers::SHIFT).is_empty() =>
            {
                self.handle_mode_key(event).await?;
            }
            _ => {}
        }
        Ok(())
    }

    /// "crustly", or the sub-agent, and the session when it is not this one.
    fn requested_by(&self, request: &ToolApprovalRequest) -> String {
        let requester = &request.requester;
        let who = requester.agent.as_deref().unwrap_or("crustly");
        if self.current_session.as_ref().map(|s| s.id) == Some(requester.session_id) {
            return who.to_string();
        }
        let title = self
            .sessions
            .iter()
            .find(|s| s.id == requester.session_id)
            .and_then(|s| s.title.as_deref())
            .unwrap_or("another session");
        format!("{who} in \"{title}\"")
    }
}

/// What a write changes in its file, line by line. `None` when it is not one
/// this can tell of, or would be refused.
fn written(request: &ToolApprovalRequest, root: &Path) -> Option<Vec<DiffLine>> {
    const MAX_BYTES: u64 = 1024 * 1024;
    let input = &request.tool_input;
    let get = |key: &str| input.get(key).and_then(Value::as_str);
    let creates = match request.tool_name.as_str() {
        "write_file" => true,
        "edit_file" => false,
        _ => return None,
    };
    let path = get("path").or_else(|| get("file_path"))?;
    check_path(path, root).ok()?;
    let path = root.join(path);
    let old = match std::fs::metadata(&path) {
        // Reading a pipe or a device would not end.
        Ok(file) if !file.is_file() || file.len() > MAX_BYTES => return None,
        Ok(_) => std::fs::read_to_string(&path).ok()?,
        Err(_) if creates => String::new(),
        Err(_) => return None,
    };
    let new = if creates {
        get("content")?.to_string()
    } else {
        edit::preview(input, &old)?
    };
    let lines = diff_lines(&old, &new)?;
    // A file taken for binary has no lines to show.
    (!lines.is_empty() || old == new).then_some(lines)
}

/// The inputs a diff says better.
const IN_THE_DIFF: [&str; 7] = [
    "content",
    "old_string",
    "new_string",
    "old_text",
    "new_text",
    "text",
    "replacement",
];

fn diff_counts(diff: &[DiffLine]) -> String {
    let count = |kind| diff.iter().filter(|line| line.kind == kind).count() as u32;
    counts(count(DiffKind::Added), count(DiffKind::Removed))
}

/// The diff, each line with its number.
fn diff_rows(t: &Theme, diff: &[DiffLine], width: usize) -> Vec<Line<'static>> {
    if diff.is_empty() {
        return vec![Line::styled("The file stays the same.", t.muted())];
    }
    let mut rows = Vec::new();
    for line in diff {
        let (mark, style) = match line.kind {
            DiffKind::Added => ("+", t.fg(t.success)),
            DiffKind::Removed => ("−", t.fg(t.danger)),
            DiffKind::Same => (" ", t.text()),
            DiffKind::Gap => {
                rows.push(Line::styled("   ⋯", t.muted()));
                continue;
            }
        };
        let mut number = format!("{:>4} ", line.number);
        let mark = format!("{mark} ");
        let room = width.saturating_sub(number.len() + 2).max(1);
        for row in wrap(&line.text, room) {
            let shown = std::mem::replace(&mut number, "     ".to_string());
            rows.push(Line::from(vec![
                Span::styled(shown, t.muted()),
                Span::styled(mark.clone(), style),
                Span::styled(row, Theme::verbatim(style)),
            ]));
        }
    }
    rows
}

/// What the call acts on, in full, and the inputs that say it.
fn subject(request: &ToolApprovalRequest) -> (String, Vec<&'static str>) {
    let input = &request.tool_input;
    let get = |key: &str| input.get(key).and_then(Value::as_str);
    if let Some(command) = get("command") {
        return (format!("$ {command}"), vec!["command"]);
    }
    if let Some(url) = get("url") {
        return match get("method") {
            Some(method) => (format!("{method} {url}"), vec!["url", "method"]),
            None => (url.to_string(), vec!["url"]),
        };
    }
    if let Some(code) = get("code") {
        return (code.to_string(), vec!["code"]);
    }
    for key in ["path", "file_path"] {
        if let Some(path) = get(key) {
            return (path.to_string(), vec![key]);
        }
    }
    let all: Vec<String> = parameters(request, &[])
        .into_iter()
        .map(|(key, value)| format!("{key}: {value}"))
        .collect();
    (
        if all.is_empty() {
            "(no parameters)".to_string()
        } else {
            all.join("\n")
        },
        vec!["*"],
    )
}

/// The inputs but those in `without`, each as text.
fn parameters(request: &ToolApprovalRequest, without: &[&str]) -> Vec<(String, String)> {
    let Some(input) = request.tool_input.as_object() else {
        return Vec::new();
    };
    if without.contains(&"*") {
        return Vec::new();
    }
    input
        .iter()
        .filter(|(key, value)| !without.contains(&key.as_str()) && !value.is_null())
        .map(|(key, value)| {
            let value = match value {
                Value::String(text) => text.clone(),
                value => value.to_string(),
            };
            (key.clone(), value)
        })
        .collect()
}

fn scope(request: &ToolApprovalRequest) -> String {
    let scopes: Vec<&str> = request
        .capabilities
        .iter()
        .map(|capability| match capability.as_str() {
            "ReadFiles" => "reads files",
            "WriteFiles" => "writes files",
            "ExecuteShell" => "runs a shell command",
            "Network" => "uses the network",
            "SystemModification" => "changes the system",
            "PlanManagement" => "changes the plan",
            other => other,
        })
        .collect();
    scopes.join(", ")
}

fn directory(app: &App, request: &ToolApprovalRequest) -> String {
    let given = request.tool_input.get("working_dir");
    let path = match given.and_then(Value::as_str) {
        Some(dir) => app.working_directory.join(dir),
        None => app.working_directory.clone(),
    };
    app.directory_shown(&path)
}

fn plain(rows: Vec<String>, color: Color) -> Vec<Line<'static>> {
    styled(rows, Style::new().fg(color))
}

/// The call's own text, never drawn as anything else.
fn exact(t: &Theme, text: &str, width: usize) -> Vec<Line<'static>> {
    styled(wrap(text, width), Theme::verbatim(t.text()))
}

fn styled(rows: Vec<String>, style: Style) -> Vec<Line<'static>> {
    rows.into_iter()
        .map(|row| Line::from(Span::styled(row, style)))
        .collect()
}

/// What the call would destroy.
fn loss(t: &Theme, request: &ToolApprovalRequest, width: usize) -> Vec<Line<'static>> {
    let warning = request.warning.as_deref();
    plain(warning.map_or(Vec::new(), |w| wrap(w, width)), t.danger)
}

/// Why the call asks and what it will do, when that is known.
fn reasons(t: &Theme, request: &ToolApprovalRequest, width: usize) -> Vec<Line<'static>> {
    let mut rows = Vec::new();
    if let Some(why) = &request.outside_proposal {
        rows.extend(wrap(&format!("Outside the approval: {why}."), width));
    }
    if let Some(preview) = &request.preview {
        rows.push("What will happen:".to_string());
        rows.extend(wrap(preview, width));
    }
    plain(rows, t.warning)
}

/// The keys. Dimmed while letters do not answer yet.
fn actions(app: &App, request: &ToolApprovalRequest, part: bool, width: usize) -> Line<'static> {
    let t = &app.theme;
    let details = app.approvals.details;
    let mut keys = vec![
        match part {
            true => ("y", "show all", "all", t.success),
            false => ("y", "allow once", "allow", t.success),
        },
        ("n", "deny", "deny", t.danger),
        match details {
            true => ("v", "back", "back", t.accent),
            false => ("v", "details", "more", t.accent),
        },
    ];
    if details {
        keys.push(("j", "raw JSON", "JSON", t.accent));
    }
    if request.outside_proposal.is_some() {
        keys.push(("r", "stop and revise", "revise", t.warning));
    }
    let needed: usize = keys.iter().map(|(_, long, ..)| long.len() + 5).sum();
    let fits = needed <= width + 3;
    let armed = app.approvals.armed();
    let mut spans = Vec::new();
    for (key, long, short, color) in keys {
        let (key_style, style) = if armed {
            (t.bold(color), t.text())
        } else {
            let dim = t.muted();
            (dim, dim)
        };
        let what = if fits {
            format!(" {long}   ")
        } else {
            format!(" {short} ")
        };
        spans.push(Span::styled(key, key_style));
        spans.push(Span::styled(what, style));
    }
    Line::from(spans)
}

/// The card's rows, without its borders, for at most `height` of them, and
/// how many of those `y` approves are missing.
fn card(
    app: &App,
    request: &ToolApprovalRequest,
    width: usize,
    height: usize,
) -> (Vec<Line<'static>>, usize) {
    let t = &app.theme;
    let bold = t.bold(t.accent);
    let gray = t.muted();
    let tool = cut(&request.tool_name, width);
    let by = cut(
        &format!("  requested by {}", app.requested_by(request)),
        width.saturating_sub(tool.chars().count()).max(1),
    );
    let title = Line::from(vec![Span::styled(tool, bold), Span::styled(by, gray)]);

    let (subject, mut said) = subject(request);
    // What would be lost comes first: the rest may not fit.
    let mut body = loss(t, request, width);
    body.extend(exact(t, &subject, width));
    body.extend(reasons(t, request, width));

    // The tool and the keys always have their rows.
    let room = height.saturating_sub(2);
    let mut missing = body.len().saturating_sub(room);
    body.truncate(room);

    if missing == 0 {
        said.extend(["working_dir", "description"]);
        let place = format!("Directory {}", visible(&directory(app, request)));
        let scope = format!("Scope {}", visible(&scope(request)));
        let one_row = format!("{place}   {scope}");
        // Each row, and whether it is part of what `y` approves.
        let placed = request.tool_input.get("working_dir").is_some();
        let mut extra = if one_row.chars().count() <= width {
            vec![(placed, one_row)]
        } else {
            vec![(placed, cut(&place, width)), (false, cut(&scope, width))]
        };
        if let Some(diff) = &request.diff {
            said.extend(IN_THE_DIFF);
            let changes = format!("Changes {}   v shows them", diff_counts(diff));
            extra.push((true, cut(&changes, width)));
        }
        for (key, value) in parameters(request, &said) {
            let lines = value.lines().count();
            let size = if lines > 1 {
                format!(" ({lines} lines)")
            } else {
                String::new()
            };
            extra.push((true, cut(&format!("{key}{size}: {value}"), width)));
        }
        if !app.input_is_blank() {
            let draft = format!("Draft kept: \"{}\"", app.input_text());
            extra.push((false, cut(&draft, width)));
        }
        let free = room - body.len();
        let shown = extra.len().min(free);
        if shown < extra.len() {
            extra.sort_by_key(|(approved, _)| !approved);
        }
        let dropped = extra.split_off(shown);
        missing = dropped.iter().filter(|(approved, _)| *approved).count();
        let extra = extra.into_iter().map(|(_, row)| row).collect();
        // Blank rows only once everything fits.
        if free > shown && shown > 0 {
            body.push(Line::from(""));
        }
        body.extend(plain(extra, t.text_muted));
        if room > body.len() {
            body.push(Line::from(""));
        }
        if room > body.len() {
            body.insert(0, Line::from(""));
        }
    }

    let mut rows = vec![title];
    rows.extend(body);
    rows.push(actions(app, request, missing > 0, width));
    (rows, missing)
}

/// The most rows a card has between its borders.
fn most_card_rows(terminal: u16) -> usize {
    (terminal / 2).max(MIN_CARD_HEIGHT) as usize - 2
}

/// Rows the card takes in a terminal of this size.
pub(super) fn card_height(app: &App, width: u16, terminal: u16) -> u16 {
    let Some(request) = app.approvals.front() else {
        return 0;
    };
    let width = width.saturating_sub(4) as usize;
    let (rows, _) = card(app, request, width, most_card_rows(terminal));
    rows.len() as u16 + 2
}

fn frame(app: &App, title: &str) -> Block<'static> {
    let t = &app.theme;
    let left = app.approvals.time_left().as_secs();
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(t.fg(t.danger))
        .padding(ratatui::widgets::Padding::horizontal(1))
        .title(Span::styled(format!(" {title} "), t.bold(t.danger)))
        .title(
            Line::from(format!(" auto-deny in {}:{:02} ", left / 60, left % 60))
                .alignment(Alignment::Right),
        )
}

/// The first request, in the dock.
pub(super) fn render_card(f: &mut Frame, app: &App, area: Rect) {
    let Some(request) = app.approvals.front() else {
        return;
    };
    let width = area.width.saturating_sub(4) as usize;
    let (rows, missing) = card(app, request, width, area.height.saturating_sub(2) as usize);
    let title = match request.warning {
        Some(_) => "This can destroy work",
        None => "Permission",
    };
    let title = match app.approvals.waiting.len() {
        1 => title.to_string(),
        waiting => format!("{title} 1/{waiting}"),
    };
    let mut block = frame(app, &title);
    if missing > 0 {
        block = block.title_bottom(format!(" +{missing} lines · v details "));
    }
    app.approvals
        .shown
        .set(if missing > 0 { Shown::Part } else { Shown::All });
    f.render_widget(Paragraph::new(rows).block(block), area);
}

/// Everything about the first request, over the whole screen.
pub(super) fn render_details(f: &mut Frame, app: &App, area: Rect) {
    let Some(request) = app.approvals.front() else {
        return;
    };
    let t = &app.theme;
    let width = area.width.saturating_sub(4) as usize;
    let mut rows = plain(
        wrap(
            &format!("Requested by {}", app.requested_by(request)),
            width,
        ),
        t.text_muted,
    );
    let loss = loss(t, request, width);
    if !loss.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(Span::styled(
            "This can destroy work",
            t.bold(t.danger),
        )));
        rows.extend(loss);
    }
    // Nothing is allowed before the end of the loss was on screen, nor of the
    // whole call when the card had no room for it.
    let mut must_see = match request.warning {
        Some(_) => rows.len(),
        None => 0,
    };
    let room = most_card_rows(app.terminal.get().height);
    let (_, missing) = card(app, request, width, room);
    let section = |rows: &mut Vec<Line<'static>>, title: &str, text: Vec<Line<'static>>| {
        rows.push(Line::from(""));
        rows.push(Line::from(Span::styled(visible(title), t.fg(t.accent))));
        rows.extend(text);
    };
    if app.approvals.json {
        let json = serde_json::to_string_pretty(&request.tool_input).unwrap_or_default();
        let json = exact(t, &json, width);
        section(&mut rows, "Tool input (JSON)", json);
        if missing > 0 {
            must_see = rows.len();
        }
    } else {
        let (subject, mut said) = subject(request);
        let subject = exact(t, &subject, width);
        section(&mut rows, "Call", subject);
        let reasons = reasons(t, request, width);
        if !reasons.is_empty() {
            section(&mut rows, "Why it asks", reasons);
        }
        if request.diff.is_some() {
            said.extend(IN_THE_DIFF);
        }
        for (key, value) in parameters(request, &said) {
            section(&mut rows, &key, exact(t, &value, width));
        }
        if missing > 0 {
            must_see = rows.len();
        }
        if let Some(diff) = &request.diff {
            if missing > 0 {
                // Up to the title, which says as much as the card does.
                must_see += 2;
            }
            let title = format!("Changes {}", diff_counts(diff));
            section(&mut rows, &title, diff_rows(t, diff, width));
        }
        let about = [
            format!("Directory {}", directory(app, request)),
            format!("Scope {}", scope(request)),
            request.tool_description.clone(),
        ];
        let about = plain(wrap(&about.join("\n"), width), t.text_muted);
        section(&mut rows, "About", about);
    }

    f.render_widget(Clear, area);
    let block = frame(app, &format!("{} · details", visible(&request.tool_name)));
    let inner = block.inner(area);
    f.render_widget(block, area);
    // The keys keep the last row.
    let text = Rect {
        height: inner.height.saturating_sub(2),
        ..inner
    };
    let max = rows.len().saturating_sub(text.height as usize);
    app.approvals.max_scroll.set(max);
    app.approvals.page.set(text.height as usize);
    let from = app.approvals.scroll.min(max);
    let part = from + (text.height as usize) < must_see;
    app.approvals
        .shown
        .set(if part { Shown::Part } else { Shown::All });
    let shown: Vec<_> = rows
        .into_iter()
        .skip(from)
        .take(text.height as usize)
        .collect();
    f.render_widget(Paragraph::new(shown), text);
    let last = Rect {
        y: inner.bottom().saturating_sub(1),
        height: 1.min(inner.height),
        ..inner
    };
    f.render_widget(Paragraph::new(actions(app, request, part, width)), last);
}

/// The terminal cannot show the request: it can only be denied.
pub(super) fn render_too_small(f: &mut Frame, app: &App) {
    app.approvals.shown.set(Shown::Nothing);
    f.render_widget(
        Paragraph::new("Terminal too small for a permission request. Enlarge it, or Esc denies.")
            .wrap(ratatui::widgets::Wrap { trim: true }),
        f.area(),
    );
}

//! `/init` and `/map` (docs/project-intelligence.md §11): both work in the
//! background and hand their result to the event loop.

use super::app::App;
use super::events::{keys, AppMode, TuiEvent};
use crate::cli::project::{self as commands, InitArgs, MapArgs};
use crate::config::Config;
use crate::llm::agent::project_annotator;
use crate::llm::provider::Provider;
use crate::project::init::{self, Decision, Item, ItemKind, Plan};
use crate::project::map::{self, MapRequest, MapService};
use crate::project::report::{self, ModelUse, RunFacts};
use crate::project::{check, root, write, ProjectError, StopSignal};
use anyhow::Result;
use clap::Parser;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(name = "/init", disable_help_flag = true)]
struct SlashInit {
    #[command(flatten)]
    args: InitArgs,
}

#[derive(Parser)]
#[command(name = "/map", disable_help_flag = true)]
struct SlashMap {
    #[command(flatten)]
    args: MapArgs,
}

/// A read-only, scrollable text.
#[derive(Debug, Clone, Default)]
pub struct TextView {
    title: String,
    text: String,
    scroll: usize,
    max_scroll: Cell<usize>,
}

impl TextView {
    pub(super) fn new(title: &str, text: String) -> Self {
        Self {
            title: title.to_string(),
            text,
            ..Default::default()
        }
    }
}

/// What `/init` or `/map` ended with.
enum Outcome {
    Text { title: String, text: String },
    Review(Box<InitReview>),
    Note(String),
}

/// An outcome on its way to the event loop, taken once.
#[derive(Clone)]
pub struct Delivery(Arc<Mutex<Option<Outcome>>>);

impl std::fmt::Debug for Delivery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Delivery")
    }
}

impl Delivery {
    fn event(outcome: Outcome) -> TuiEvent {
        TuiEvent::ProjectResult(Self(Arc::new(Mutex::new(Some(outcome)))))
    }
}

enum RowKind {
    Item(Item),
    /// Id of an unresolved question.
    Question(String),
    Nested(String),
    ManualEdit(String),
}

struct Row {
    kind: RowKind,
    accepted: bool,
    text: String,
    /// Shown in full when the row is selected.
    detail: String,
}

/// The review of `/init`, stage 7.
pub struct InitReview {
    plan: Plan,
    lock: write::Lock,
    facts: RunFacts,
    rows: Vec<Row>,
    /// Discovery ran out of time.
    partial: bool,
    selected: usize,
    /// Text being typed for the selected row.
    editing: Option<String>,
    message: Option<String>,
}

impl InitReview {
    fn new(plan: Plan, lock: write::Lock, facts: RunFacts) -> Self {
        let partial = plan.profile.truncated.iter().any(|t| t == "timeout");
        let mut rows: Vec<Row> = plan
            .items()
            .into_iter()
            .map(|item| {
                let detail = commands::item_text(&item);
                Row {
                    // Not found is not gone when the search was cut short.
                    accepted: !(partial && item.kind == ItemKind::Removed),
                    text: detail.lines().next().unwrap_or_default().to_string(),
                    detail,
                    kind: RowKind::Item(item),
                }
            })
            .collect();
        for question in &plan.profile.unresolved {
            rows.push(Row {
                kind: RowKind::Question(question.id.clone()),
                accepted: false,
                text: question.question.clone(),
                detail: "Press e to answer with a command, or leave it open.".to_string(),
            });
        }
        for path in plan.nested_proposals() {
            rows.push(Row {
                text: format!("Create {path}"),
                kind: RowKind::Nested(path),
                accepted: false,
                detail: "A block with the commands and components of this sub-project.".to_string(),
            });
        }
        for edit in plan.manual_edits() {
            rows.push(Row {
                text: format!("Replace the hand-edited block in {}", edit.path),
                detail: commands::manual_edit_text(&edit),
                kind: RowKind::ManualEdit(edit.path),
                accepted: false,
            });
        }
        Self {
            plan,
            lock,
            facts,
            rows,
            partial,
            selected: 0,
            editing: None,
            message: None,
        }
    }

    /// Whether there is anything to decide or to write.
    fn is_empty(&self) -> bool {
        self.rows.is_empty()
            && self.plan.files().iter().all(|f| {
                !matches!(
                    f.action,
                    init::FileAction::Created | init::FileAction::Updated
                )
            })
    }

    fn row_title(row: &Row) -> &'static str {
        match &row.kind {
            RowKind::Item(item) => commands::item_title(item.kind),
            RowKind::Question(_) => "Open questions",
            RowKind::Nested(_) => "Sub-projects",
            RowKind::ManualEdit(_) => "Edited by hand",
        }
    }

    fn start_editing(&mut self) {
        let text = match self.rows.get(self.selected).map(|r| &r.kind) {
            Some(RowKind::Question(_)) => String::new(),
            Some(RowKind::Item(item)) if item.kind != ItemKind::Removed => {
                let finding = self.plan.profile.get(&item.id);
                match item.kind {
                    ItemKind::Description => item.new.clone(),
                    _ => finding.map(|f| f.text("run").map_or_else(|| f.summary(), str::to_string)),
                }
                .unwrap_or_default()
            }
            _ => return,
        };
        self.message = None;
        self.editing = Some(text);
    }

    fn finish_editing(&mut self) {
        let Some(text) = self.editing.take() else {
            return;
        };
        let row = &mut self.rows[self.selected];
        let result = match &row.kind {
            RowKind::Item(item) => self.plan.decide(item, Decision::Edit(text.clone())),
            RowKind::Question(_) if text.trim().is_empty() => return,
            RowKind::Question(id) => self.plan.answer(id, &text),
            _ => return,
        };
        match result {
            Ok(()) => {
                row.accepted = true;
                row.text = match &row.kind {
                    RowKind::Item(item) => format!("○ {}: {text}   [you]", item.key),
                    _ => format!("{} {text}", row.text),
                };
                row.detail.clone_from(&row.text);
                // Answered: the question is gone from the plan.
                if let RowKind::Question(_) = row.kind {
                    self.rows.remove(self.selected);
                    self.selected = self.selected.min(self.rows.len().saturating_sub(1));
                    self.message = Some(format!("Recorded: {text}"));
                }
            }
            Err(reason) => {
                self.message = Some(reason);
                self.editing = Some(text);
            }
        }
    }

    /// Put the decisions in the plan.
    fn settle(&mut self) -> Result<(), String> {
        for row in &self.rows {
            match &row.kind {
                RowKind::Item(item) if !row.accepted => {
                    self.plan.decide(item, Decision::Decline)?
                }
                RowKind::Nested(path) | RowKind::ManualEdit(path) if row.accepted => {
                    self.plan.approved.insert(path.clone());
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn write(mut self) -> String {
        if let Err(reason) = self.settle() {
            return format!("/init: {reason}");
        }
        let nested: Vec<String> = self.plan.approved.iter().cloned().collect();
        let written = write::check_writable(&self.plan.root, &nested)
            .and_then(|()| self.plan.commit(&self.lock));
        match written {
            Ok(written) => {
                self.facts.written = written;
                report::text(&self.plan, &self.facts)
            }
            Err(err) => format!("/init: {err}"),
        }
    }
}

/// What a background `/init` needs.
struct InitJob {
    config: Arc<Config>,
    args: InitArgs,
    directory: PathBuf,
    provider: Arc<dyn Provider>,
    stop: StopSignal,
}

async fn run_init(job: InitJob) -> Result<Outcome, ProjectError> {
    let started = Instant::now();
    let InitJob {
        config,
        args,
        directory,
        provider,
        stop,
    } = job;
    let root = root::find_root(&directory, args.root.as_deref())?;
    let options = commands::init_config(&config, &args);
    if args.check {
        let result = commands::run_check(&root, options, &stop).await?;
        return Ok(Outcome::Note(check_text(&result)));
    }
    let dry = args.dry_run || args.diff;
    let lock = if dry { None } else { Some(write::lock(&root)?) };
    let mut facts = RunFacts {
        dry,
        ..Default::default()
    };
    if let Some(warning) = lock.as_ref().and_then(|l| l.warning.clone()) {
        facts.warnings.push(warning);
    }
    if let Some(run) = write::interrupted(&root).filter(|_| !dry) {
        facts.warnings.push(format!(
            "an earlier run was interrupted while writing: {}. `crustly project init` in a \
             terminal offers to restore the originals",
            run.describe()
        ));
    }
    let mut plan = init::prepare(&root, options, !dry, &stop).await?;
    plan.warnings.extend(config.ignored_keys.iter().cloned());
    if args.yes && plan.profile.truncated.iter().any(|t| t == "timeout") {
        return Err(ProjectError::Timeout);
    }
    if describes(&args) && !plan.undescribed().is_empty() {
        let model = provider.default_model().to_string();
        let cache = plan
            .config
            .map
            .as_ref()
            .map(|options| MapService::shared(&root, options));
        let done = project_annotator::annotate(
            &mut plan,
            &provider,
            &model,
            cache.as_deref(),
            args.max_tokens.unwrap_or(config.project_init.max_tokens),
            &stop,
        )
        .await;
        facts.model = Some(ModelUse {
            name: done.model,
            local: done.local,
            described: done.described,
            input_tokens: done.input_tokens,
            output_tokens: done.output_tokens,
        });
        facts.warnings.extend(done.warnings);
    }
    if stop.cancelled() {
        return Err(ProjectError::Interrupted);
    }
    facts.elapsed = started.elapsed();
    let Some(lock) = lock else {
        let text = if args.diff {
            commands::diffs(&plan)
        } else {
            report::text(&plan, &facts)
        };
        return Ok(Outcome::Text {
            title: "/init: nothing was written".to_string(),
            text: if text.is_empty() {
                "No changes.".to_string()
            } else {
                text
            },
        });
    };
    if args.yes && !args.accept_inferred {
        plan.drop_new_descriptions();
    }
    let review = InitReview::new(plan, lock, facts);
    if args.yes || review.is_empty() {
        let mut review = review;
        if args.yes {
            // Questions, nested files and hand-edited blocks stay as they
            // are: `--yes` does not cover them.
            review.rows.clear();
        }
        return tokio::task::spawn_blocking(move || Outcome::Note(review.write()))
            .await
            .map_err(|e| ProjectError::Write(e.to_string()));
    }
    Ok(Outcome::Review(Box::new(review)))
}

fn describes(args: &InitArgs) -> bool {
    !args.no_llm && !args.check && (!args.yes || args.accept_inferred)
}

fn check_text(result: &check::CheckResult) -> String {
    let mut lines: Vec<String> = result.notes.iter().map(|n| format!("Note: {n}")).collect();
    if result.differences.is_empty() {
        lines.push("The project profile is up to date.".to_string());
    } else {
        lines.push("The project profile is stale. /init updates it.".to_string());
        lines.extend(result.differences.iter().map(|d| format!("- {d}")));
    }
    lines.join("\n")
}

async fn run_map(
    config: &Config,
    args: MapArgs,
    directory: &Path,
    stop: &StopSignal,
) -> Result<Outcome, ProjectError> {
    if let Some(reason) = commands::map_unavailable(config) {
        return Ok(Outcome::Note(format!("/map: {reason}")));
    }
    let root = root::find_root(directory, None)?;
    let mut focus = Vec::new();
    for item in &args.focus {
        match map::focus_item(&root, directory, item) {
            Ok(item) => focus.push(item),
            Err(reason) => return Ok(Outcome::Note(format!("/map: {reason}"))),
        }
    }
    let request = MapRequest {
        budget: args.max_tokens,
        focus,
        include_tests: args.include_tests || config.repo_map.include_tests,
        explain: args.explain,
        refresh: args.refresh,
        ..Default::default()
    };
    let output = MapService::shared(&root, &config.map_inventory())
        .map(&request, stop)
        .await?;
    let shown = if args.focus.is_empty() {
        "none".to_string()
    } else {
        args.focus.join(", ")
    };
    let mut text = format!(
        "Budget: {} of {} tokens   Focus: {shown}   Generation: {}\n\n",
        output.tokens,
        output.budget,
        &output.generation[..8]
    );
    if !output.truncated.is_empty() {
        text.push_str(&format!(
            "Limits reached: {}\n\n",
            output.truncated.join(", ")
        ));
    }
    if args.explain {
        text.push_str(&output.explanation());
    } else {
        text.push_str(&output.text);
    }
    Ok(Outcome::Text {
        title: "/map".to_string(),
        text,
    })
}

/// The part of a clap error that says what is wrong.
fn argument_error(err: &clap::Error) -> String {
    let text = err.to_string();
    let text = text.split("\n\n").next().unwrap_or_default();
    text.trim_start_matches("error: ").to_string()
}

impl App {
    /// The configuration `/init` and `/map` follow.
    pub fn set_config(&mut self, config: Arc<Config>) {
        self.config = config;
    }

    pub(super) async fn init_command(&mut self, command: &str) -> Result<()> {
        // A finished analysis is waiting for its review.
        if self.init_review.is_some() {
            return self.switch_mode(AppMode::ProjectInit).await;
        }
        let args = match SlashInit::try_parse_from(command.split_whitespace()) {
            Ok(parsed) => parsed.args,
            Err(err) => {
                self.push_memory_note(argument_error(&err));
                return Ok(());
            }
        };
        if args.verify_commands || args.json || args.quiet {
            self.push_memory_note(
                "--verify-commands, --json and --quiet need the command line: \
                 `crustly project init`."
                    .to_string(),
            );
            return Ok(());
        }
        if self.project_job {
            self.push_memory_note("/init or /map is still working.".to_string());
            return Ok(());
        }
        let provider = match &args.provider {
            Some(name) => match crate::llm::provider::create_named_provider(&self.config, name) {
                Ok(provider) => provider,
                Err(err) => {
                    self.push_memory_note(format!("--provider {name}: {err:#}"));
                    return Ok(());
                }
            },
            None => self.agent_service.shared_provider(),
        };
        let mut note = "Analysing the project…".to_string();
        if describes(&args) && !provider.is_local() {
            note.push_str(&format!(
                " To describe components, their paths, type names and signatures are sent to \
                 {}, no file contents (`/init --no-llm` avoids it).",
                provider.name()
            ));
        }
        self.push_memory_note(note);
        let timeout = args
            .timeout
            .unwrap_or(Duration::from_secs(self.config.project_init.timeout));
        let job = InitJob {
            config: self.config.clone(),
            args,
            directory: self.working_directory.clone(),
            provider,
            stop: StopSignal::within(timeout),
        };
        self.start_job("/init", run_init(job));
        Ok(())
    }

    pub(super) fn map_command(&mut self, command: &str) {
        let args = match SlashMap::try_parse_from(command.split_whitespace()) {
            Ok(parsed) => parsed.args,
            Err(err) => {
                self.push_memory_note(argument_error(&err));
                return;
            }
        };
        if args.json {
            self.push_memory_note("--json needs the command line: `crustly project map`.".into());
            return;
        }
        if self.project_job {
            self.push_memory_note("/init or /map is still working.".to_string());
            return;
        }
        let (config, directory) = (self.config.clone(), self.working_directory.clone());
        let stop = StopSignal::within(Duration::from_secs(config.project_init.timeout));
        self.start_job("/map", async move {
            run_map(&config, args, &directory, &stop).await
        });
    }

    fn start_job(
        &mut self,
        name: &'static str,
        job: impl std::future::Future<Output = Result<Outcome, ProjectError>> + Send + 'static,
    ) {
        self.project_job = true;
        let sender = self.event_sender();
        // A second task, so that a panic still ends the job.
        let job = tokio::spawn(job);
        tokio::spawn(async move {
            let outcome = match job.await {
                Ok(Ok(outcome)) => outcome,
                Ok(Err(err)) => Outcome::Note(format!("{name}: {err}")),
                Err(err) => Outcome::Note(format!("{name} failed: {err}")),
            };
            let _ = sender.send(Delivery::event(outcome));
        });
    }

    pub(super) async fn project_result(&mut self, delivery: Delivery) -> Result<()> {
        self.project_job = false;
        let outcome = delivery.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        // Another screen, an approval above all, is not taken away.
        let free = self.mode == AppMode::Chat;
        match outcome {
            None => {}
            Some(Outcome::Note(text)) => self.push_memory_note(text),
            Some(Outcome::Text { title, text }) => {
                self.text_view = TextView {
                    title,
                    text,
                    ..Default::default()
                };
                if free {
                    self.switch_mode(AppMode::ProjectText).await?;
                } else {
                    self.push_memory_note("The result is ready: run the command again.".into());
                }
            }
            Some(Outcome::Review(review)) => {
                self.init_review = Some(review);
                if free {
                    self.switch_mode(AppMode::ProjectInit).await?;
                } else {
                    self.push_memory_note("/init is ready: type /init to review it.".into());
                }
            }
        }
        Ok(())
    }

    pub(super) async fn handle_project_text_key(&mut self, event: KeyEvent) -> Result<()> {
        let view = &mut self.text_view;
        let max = view.max_scroll.get();
        if keys::is_cancel(&event) {
            self.switch_mode(AppMode::Chat).await?;
        } else if keys::is_up(&event) {
            view.scroll = view.scroll.min(max).saturating_sub(1);
        } else if keys::is_down(&event) {
            view.scroll = (view.scroll + 1).min(max);
        } else if keys::is_page_up(&event) {
            view.scroll = view.scroll.min(max).saturating_sub(10);
        } else if keys::is_page_down(&event) {
            view.scroll = (view.scroll + 10).min(max);
        }
        Ok(())
    }

    pub(super) async fn handle_project_init_key(&mut self, event: KeyEvent) -> Result<()> {
        let Some(review) = self.init_review.as_mut() else {
            return self.switch_mode(AppMode::Chat).await;
        };
        if let Some(text) = &mut review.editing {
            match event.code {
                KeyCode::Esc => {
                    review.editing = None;
                    review.message = None;
                }
                KeyCode::Enter => review.finish_editing(),
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(c)
                    if !event
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    text.push(c);
                }
                _ => {}
            }
            return Ok(());
        }
        let last = review.rows.len().saturating_sub(1);
        if keys::is_cancel(&event) {
            self.init_review = None;
            self.push_memory_note("/init: nothing was written.".to_string());
            return self.switch_mode(AppMode::Chat).await;
        } else if keys::is_up(&event) {
            review.selected = review.selected.saturating_sub(1);
        } else if keys::is_down(&event) {
            review.selected = (review.selected + 1).min(last);
        } else if keys::is_page_up(&event) {
            review.selected = review.selected.saturating_sub(10);
        } else if keys::is_page_down(&event) {
            review.selected = (review.selected + 10).min(last);
        } else {
            match event.code {
                KeyCode::Char(' ') => {
                    if let Some(row) = review.rows.get_mut(review.selected) {
                        if !matches!(row.kind, RowKind::Question(_)) {
                            row.accepted = !row.accepted;
                        }
                    }
                }
                KeyCode::Char('e') => review.start_editing(),
                KeyCode::Char('w') => {
                    if let Some(review) = self.init_review.take() {
                        self.start_job("/init", async move {
                            tokio::task::spawn_blocking(move || Outcome::Note(review.write()))
                                .await
                                .map_err(|e| ProjectError::Write(e.to_string()))
                        });
                    }
                    return self.switch_mode(AppMode::Chat).await;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn frame_block(title: &str) -> Block<'_> {
    let style = Style::default().fg(Color::Cyan);
    Block::default()
        .borders(Borders::ALL)
        .border_style(style)
        .title(Span::styled(
            format!(" {title} "),
            style.add_modifier(Modifier::BOLD),
        ))
}

pub(super) fn render_text(f: &mut Frame, app: &App, area: Rect) {
    let view = &app.text_view;
    let lines: Vec<Line> = view.text.lines().map(Line::from).collect();
    let visible = area.height.saturating_sub(2) as usize;
    let max = lines.len().saturating_sub(visible);
    view.max_scroll.set(max);
    let scroll = u16::try_from(view.scroll.min(max)).unwrap_or(u16::MAX);
    let title = format!("{} (↑/↓ to scroll, Esc to close)", view.title);
    f.render_widget(
        Paragraph::new(lines)
            .scroll((scroll, 0))
            .block(frame_block(&title)),
        area,
    );
}

pub(super) fn render_init(f: &mut Frame, app: &App, area: Rect) {
    let Some(review) = &app.init_review else {
        return;
    };
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(9)])
        .split(area);

    let dim = Style::default().fg(Color::DarkGray);
    let heading = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let mut lines = Vec::new();
    let mut at = 0;
    let mut title = "";
    for (index, row) in review.rows.iter().enumerate() {
        let next = InitReview::row_title(row);
        if next != title {
            title = next;
            lines.push(Line::from(Span::styled(title, heading)));
        }
        let selected = index == review.selected;
        if selected {
            at = lines.len();
        }
        let mark = match row.kind {
            RowKind::Question(_) => " ? ",
            _ if row.accepted => "[x]",
            _ => "[ ]",
        };
        let style = match (selected, row.accepted) {
            (true, _) => Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
            (false, true) => Style::default().fg(Color::White),
            (false, false) => dim,
        };
        let cursor = if selected { ">" } else { " " };
        lines.push(Line::from(Span::styled(
            format!("{cursor} {mark} {}", row.text),
            style,
        )));
    }
    if review.rows.is_empty() {
        lines.push(Line::from("Only derived data changed."));
    }
    let visible = parts[0].height.saturating_sub(2) as usize;
    let scroll = (at + 2)
        .saturating_sub(visible)
        .min(lines.len().saturating_sub(visible));
    f.render_widget(
        Paragraph::new(lines)
            .scroll((u16::try_from(scroll).unwrap_or(u16::MAX), 0))
            .block(frame_block(if review.partial {
                "/init: review of a PARTIAL result, discovery ran out of time"
            } else {
                "/init: review"
            })),
        parts[0],
    );

    let mut detail = Vec::new();
    match &review.editing {
        Some(text) => {
            detail.push(Line::from(format!("New value: {text}█")));
            detail.push(Line::from(Span::styled(
                "Enter to accept, Esc to cancel",
                dim,
            )));
        }
        None => {
            detail.push(Line::from(Span::styled(
                "Space: accept or decline   e: edit or answer   w: write the files   Esc: quit",
                dim,
            )));
        }
    }
    if let Some(message) = &review.message {
        detail.push(Line::from(Span::styled(
            message.as_str(),
            Style::default().fg(Color::Red),
        )));
    }
    if review.editing.is_none() {
        if let Some(row) = review.rows.get(review.selected) {
            detail.extend(row.detail.lines().map(Line::from));
        }
    }
    f.render_widget(
        Paragraph::new(detail)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).border_style(dim)),
        parts[1],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_partial_result_removes_nothing_by_itself() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
        let package = root.join("web/package.json");
        std::fs::write(&package, r#"{"name":"web","scripts":{"test":"vitest"}}"#).unwrap();
        let stop = StopSignal::within(Duration::from_secs(60));
        let plan = || init::prepare(&root, init::InitConfig::default(), true, &stop);
        plan()
            .await
            .unwrap()
            .commit(&write::lock(&root).unwrap())
            .unwrap();
        let read = || std::fs::read_to_string(root.join(init::PROFILE_PATH)).unwrap();
        let before = read();
        assert!(before.contains("npm test"));

        // As if the time had run out before `web/`.
        std::fs::remove_file(&package).unwrap();
        let mut partial = plan().await.unwrap();
        partial.profile.truncated.push("timeout".to_string());
        let review = InitReview::new(partial, write::lock(&root).unwrap(), RunFacts::default());
        assert!(review.partial);
        assert!(review
            .rows
            .iter()
            .any(|r| matches!(&r.kind, RowKind::Item(i) if i.kind == ItemKind::Removed)));
        review.write();
        let after = crate::project::profile::Profile::parse(&read()).unwrap();
        assert!(after.find("command", "web", "command.test").is_some());
        assert!(after.projects.iter().any(|p| p.path == "web"));
    }

    #[test]
    fn slash_arguments_follow_the_command_line_rules() {
        let parse = |line: &str| SlashInit::try_parse_from(line.split_whitespace());
        assert!(
            parse("/init --no-llm --exclude vendor/")
                .unwrap()
                .args
                .no_llm
        );
        assert!(parse("/init --check --yes").is_err());
        let err = parse("/init --accept-inferred").err().unwrap();
        assert!(argument_error(&err).contains("--yes"));
        let map = SlashMap::try_parse_from(["/map", "src/a.rs", "Store"]).unwrap();
        assert_eq!(map.args.focus.len(), 2);
        assert_eq!(map.args.max_tokens, 2048);
    }
}

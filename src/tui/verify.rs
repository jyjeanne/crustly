//! `/verify` (docs/verification-engine.md §11): the project's checks from the
//! chat, the question whether to trust them, and their progress.

use super::app::{App, Ended};
use super::chat_mode::{ModeReason, RequestMode};
use super::events::{keys, AppMode, TuiEvent};
use super::keymap;
use super::text::wrap;
use super::theme::Theme;
use super::transcript::LiveReply;
use crate::cli::verify as commands;
use crate::llm::agent::authorization::RunAuthority;
use crate::llm::agent::service::gate::{
    Trust, TrustAnswer, TrustCallback, TrustRequest, TRUST_WARNING,
};
use crate::llm::agent::service::RequestOptions;
use crate::llm::agent::{AgentError, AgentEvent, AgentResponse, ChatMode};
use crate::verification::engine::{Event, Scope, Watcher};
use crate::verification::propose::Proposal;
use crate::verification::report::seconds;
use crate::verification::{Report, Verdict};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::cell::Cell;
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const USAGE: &str = "`/verify [kind or id…]` runs the project's checks; \
     `/verify fix` also has the model correct what they report. \
     `/verify status`, `trust`, `trust withdraw`, `init`, `accept`, `restore`.";

/// Where the answer to a question goes, once.
#[derive(Debug, Clone)]
pub struct Reply(Arc<Mutex<Option<oneshot::Sender<TrustAnswer>>>>);

impl Reply {
    fn send(&self, answer: TrustAnswer) {
        let sender = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(sender) = sender {
            let _ = sender.send(answer);
        }
    }

    /// Nobody waits for it any more: the request was cancelled.
    fn is_closed(&self) -> bool {
        let sender = self.0.lock().unwrap_or_else(|e| e.into_inner());
        sender.as_ref().is_none_or(|s| s.is_closed())
    }
}

/// What verification, in the background, tells the event loop.
#[derive(Debug, Clone)]
pub enum VerifyEvent {
    Progress(Event),
    Ask(TrustRequest, Reply),
    Proposed(Box<Proposal>),
    Text(String),
    Done(Uuid, Box<Done>),
}

/// How checks that the user or a plan asked for ended.
#[derive(Debug, Clone)]
pub struct Done {
    /// The plan that ends with them.
    plan: Option<Uuid>,
    result: Result<(Report, Option<AgentResponse>), String>,
}

/// Asks in the TUI.
pub fn trust_callback(sender: mpsc::UnboundedSender<TuiEvent>) -> TrustCallback {
    Arc::new(move |request| {
        let sender = sender.clone();
        Box::pin(async move {
            let (tx, rx) = oneshot::channel();
            let reply = Reply(Arc::new(Mutex::new(Some(tx))));
            let _ = sender.send(TuiEvent::Verify(VerifyEvent::Ask(request, reply)));
            rx.await.unwrap_or(TrustAnswer::Unanswered)
        })
    })
}

/// Sends progress to the event loop.
pub struct Progress(pub mpsc::UnboundedSender<TuiEvent>);

impl Watcher for Progress {
    fn on(&self, event: Event) {
        let _ = self.0.send(TuiEvent::Verify(VerifyEvent::Progress(event)));
    }
}

enum Question {
    /// Checks are about to run.
    Ask(Reply),
    /// `/verify trust`: with the hashes of what is shown.
    Trust(TrustRequest, Vec<String>),
    /// `/verify init`.
    Init(Box<Proposal>),
}

struct Dialog {
    question: Question,
    text: String,
    scroll: usize,
    max_scroll: Cell<usize>,
    /// When it came on screen, or the last key that was no answer.
    quiet_since: Instant,
}

/// A letter sooner than this after another key belongs to a text the user is
/// typing, and answers nothing.
const TYPING: Duration = Duration::from_millis(400);

/// The checks of the request in flight.
#[derive(Default)]
struct Running {
    correction: Option<(u32, u32)>,
    waiting: bool,
    total: usize,
    finished: Vec<String>,
    now: Option<(String, Instant)>,
}

/// What the TUI keeps for verification.
#[derive(Default)]
pub struct VerifyState {
    dialog: Option<Dialog>,
    /// Questions that wait for the one on screen.
    waiting: VecDeque<Dialog>,
    running: Running,
    /// The last plan that ran.
    plan: Option<Uuid>,
    /// Files its tasks changed, in all its runs. `None` when some are not
    /// known: then every automatic check runs, and corrects nothing.
    plan_changed: Option<BTreeSet<String>>,
}

impl App {
    /// `/verify …`.
    pub(super) async fn verify_command(&mut self, command: &str) -> Result<()> {
        let words: Vec<String> = command
            .split_whitespace()
            .skip(1)
            .map(str::to_string)
            .collect();
        let first = words.first().map(String::as_str);
        let verifier = self.agent_service.verifier();
        match (first, words.len()) {
            (Some("help"), 1) => self.say(USAGE),
            (Some("status"), 1) => self.in_background(async move {
                let status = verifier.status().await;
                let text = commands::render_status(&status, false);
                VerifyEvent::Text(text.unwrap_or_else(|e| e.to_string()))
            }),
            (Some("trust"), 1) => {
                let status = verifier.status().await;
                if let Some(error) = status.error {
                    self.say(error);
                    return Ok(());
                }
                let new = status
                    .checks
                    .into_iter()
                    .filter(|(_, t)| *t != Trust::Trusted);
                let request = TrustRequest {
                    root: status.root,
                    checks: new.map(|(check, _)| check).collect(),
                };
                if request.checks.is_empty() {
                    self.say(
                        "Nothing to trust: there is no check, or all are trusted already. \
                         `/verify trust withdraw` forgets the trusted ones.",
                    );
                    return Ok(());
                }
                let hashes = hashes(&request);
                self.ask(trust_text(&request), Question::Trust(request, hashes));
            }
            (Some("trust"), 2) if words[1] == "withdraw" => self.in_background(async move {
                VerifyEvent::Text(match verifier.withdraw_trust().await {
                    Ok(n) => format!("{n} trusted commands forgotten."),
                    Err(e) => format!("Could not withdraw the trust: {e:#}"),
                })
            }),
            (Some("init"), 1) => self.in_background(async move {
                let root = verifier.root().to_path_buf();
                let proposal = tokio::task::spawn_blocking(move || Proposal::new(&root)).await;
                match proposal {
                    Ok(Ok(proposal)) => VerifyEvent::Proposed(Box::new(proposal)),
                    Ok(Err(why)) => VerifyEvent::Text(why),
                    Err(e) => VerifyEvent::Text(e.to_string()),
                }
            }),
            (Some("accept"), 1) => self.in_background(async move {
                VerifyEvent::Text(match verifier.accept_flags().await {
                    Some(report) => report.to_string(),
                    None => "The last report has no change to accept.".to_string(),
                })
            }),
            (Some("restore"), 1) => self.in_background(async move {
                VerifyEvent::Text(match verifier.restore() {
                    Ok(done) => commands::restored(done),
                    Err(e) => format!("Could not restore: {e}"),
                })
            }),
            _ => {
                let fix = first == Some("fix");
                let checks = verifier.checks();
                let names = words.into_iter().skip(usize::from(fix)).collect();
                let scope = match checks.error {
                    Some(error) => Err(error),
                    None => commands::scope(&checks, names),
                };
                match scope {
                    Ok(scope) => {
                        self.show_user_message(command);
                        self.start_checks(scope, None, fix, RunAuthority::Chat, None);
                    }
                    Err(error) => self.say(format!("{error}\n\n{USAGE}")),
                }
            }
        }
        Ok(())
    }

    fn in_background(&self, work: impl std::future::Future<Output = VerifyEvent> + Send + 'static) {
        let sender = self.event_sender();
        tokio::spawn(async move {
            let _ = sender.send(TuiEvent::Verify(work.await));
        });
    }

    fn start_checks(
        &mut self,
        scope: Scope,
        edits: Option<BTreeSet<String>>,
        fix: bool,
        authority: RunAuthority,
        plan: Option<Uuid>,
    ) {
        let Some(session) = self.current_session.as_ref().map(|s| s.id) else {
            return;
        };
        if self.executing_plan || self.is_busy() {
            self.notify("Wait for the answer, or press Esc to stop it");
            return;
        }
        let cancel = CancellationToken::new();
        self.is_processing = true;
        self.processing_session = Some(session);
        self.processing_started = Some(Instant::now());
        self.error_message = None;
        self.runs.insert(session, cancel.clone());
        // A correction is shown like any other reply.
        self.live_reply = Some(LiveReply::default());
        self.verify.running = Running::default();

        let agent = self.agent_service.clone();
        // What a formatter or the model then changes is part of the plan.
        let step = crate::git::PlanStep {
            plan_id: plan,
            task_id: None,
        };
        let writes = fix || plan.is_some();
        self.request_mode = writes.then_some(RequestMode {
            mode: ChatMode::Code,
            why: match plan {
                Some(_) => ModeReason::Plan,
                None => ModeReason::ThisMessage,
            },
        });
        let recorder = writes.then(|| agent.recorder(session, step, "checks"));
        let sender = self.event_sender();
        let (events, mut reported) = mpsc::unbounded_channel::<AgentEvent>();
        self.in_background(async move {
            let options = RequestOptions {
                cancel,
                authority,
                events: Some(events),
                recorder: recorder.flatten(),
                ..Default::default()
            };
            let run = agent.verify(scope, edits, fix.then_some(session), options);
            tokio::pin!(run);
            let forward = |event| {
                let _ = sender.send(TuiEvent::Agent(session, event));
            };
            let result = loop {
                tokio::select! {
                    biased;
                    Some(event) = reported.recv() => forward(event),
                    result = &mut run => break result,
                }
            };
            while let Ok(event) = reported.try_recv() {
                forward(event);
            }
            let result = result.map_err(|e| e.to_string());
            VerifyEvent::Done(session, Box::new(Done { plan, result }))
        });
    }

    /// A plan starts, or goes on. Called while its tasks still have the
    /// states of the run before.
    pub(super) fn plan_checks_begin(&mut self) {
        let Some(plan) = &self.current_plan else {
            return;
        };
        if self.verify.plan == Some(plan.id) {
            return;
        }
        let pending = |t: &crate::plan::PlanTask| t.status == crate::plan::TaskStatus::Pending;
        let new = plan.tasks.iter().all(pending);
        self.verify.plan = Some(plan.id);
        self.verify.plan_changed = new.then(BTreeSet::new);
    }

    /// A task ended without a report of what it changed.
    pub(super) fn plan_changes_unknown(&mut self) {
        self.verify.plan_changed = None;
    }

    /// Note what a plan's task changed. Why it failed, if its checks do.
    pub(super) fn plan_task_checked(&mut self, response: &AgentResponse) -> Option<String> {
        let report = response.verification.as_ref()?;
        if let Some(changed) = &mut self.verify.plan_changed {
            changed.extend(report.changed.iter().cloned());
        }
        if report.cancelled {
            return Some("its checks were cancelled".to_string());
        }
        (report.verdict == Verdict::Failed).then(|| format!("the checks fail ({})", report.reason))
    }

    /// All tasks of the current plan are done: its checks decide (VER-56).
    pub(super) async fn finish_plan(&mut self, authority: RunAuthority) -> Result<()> {
        let Some(id) = self.current_plan.as_ref().map(|p| p.id) else {
            return Ok(());
        };
        if !self.agent_service.verification_enabled() {
            let report = Report::not_run("verification is off");
            return self.plan_verdict(id, Ok(&report)).await;
        }
        self.save_plan().await?;
        self.say("All tasks are done. Checking the project…");
        // Without its files, old problems and those of the plan look alike.
        let edits = self.verify.plan_changed.clone();
        let fix = self.config.verification.auto_correct && edits.is_some();
        self.start_checks(Scope::Full, edits, fix, authority, Some(id));
        Ok(())
    }

    async fn plan_verdict(&mut self, id: Uuid, result: Result<&Report, &str>) -> Result<()> {
        let mine = self.current_plan.as_ref().is_some_and(|p| p.id == id);
        let mut plan = match mine {
            true => self.current_plan.clone(),
            false => self.plan_service.find_by_id(id).await?,
        };
        let Some(plan) = &mut plan else {
            return Ok(());
        };
        if let (Ok(report), Some(changed)) = (result, &mut self.verify.plan_changed) {
            if self.verify.plan == Some(id) {
                changed.extend(report.changed.iter().cloned());
            }
        }
        let good = |v| matches!(v, Verdict::Verified | Verdict::Partial | Verdict::NotRun);
        let (completed, verdict) = match result {
            Ok(report) => (good(report.verdict), report.to_string()),
            Err(error) => (false, format!("Not verified: {error}")),
        };
        let text = if completed {
            plan.complete();
            format!(
                "✓ Plan '{}' completed successfully!\nAll {} tasks have been executed.\n\n{verdict}",
                plan.title,
                plan.tasks.len()
            )
        } else {
            plan.fail();
            format!(
                "! All {} tasks of plan '{}' were executed, but it is not completed.\n\n\
                 {verdict}\n\n`/verify fix` has the model correct failed checks; approving the \
                 plan again (Ctrl+P, then y) checks it again.",
                plan.tasks.len(),
                plan.title
            )
        };
        if !mine {
            self.plan_service.update(plan).await?;
            return Ok(());
        }
        self.current_plan = Some(plan.clone());
        self.save_plan().await?;
        self.say(text);
        if let Some(session) = self.current_session.as_ref().filter(|_| completed) {
            self.offer_commit(session.id);
        }
        Ok(())
    }

    pub(super) async fn verify_event(&mut self, event: VerifyEvent) -> Result<()> {
        match event {
            VerifyEvent::Progress(event) => self.verify.running.note(event),
            VerifyEvent::Text(text) => self.say(text),
            VerifyEvent::Ask(request, reply) => {
                self.ask(trust_text(&request), Question::Ask(reply));
            }
            VerifyEvent::Proposed(proposal) => {
                let mut text = proposal.text.clone();
                for warning in &proposal.warnings {
                    text.push_str(&format!("\n! {warning}"));
                }
                self.ask(text, Question::Init(proposal));
            }
            VerifyEvent::Done(session, done) => {
                let here = self.current_session.as_ref().map(|s| s.id) == Some(session);
                self.runs.remove(&session);
                self.refresh_branch();
                if self.processing_session == Some(session) {
                    self.processing_session = None;
                    self.verify.running = Running::default();
                }
                let result = done.result.as_ref();
                if result.is_err() {
                    self.stop_queue(session);
                }
                match result {
                    Ok((_, Some(response))) if here => {
                        // The verdict is under the answer.
                        self.complete_response(response.clone()).await?;
                        if done.plan.is_none() {
                            self.offer_commit(session);
                        }
                    }
                    Ok((report, None)) if here => {
                        self.live_reply = None;
                        self.end_reply(match report.verdict {
                            _ if report.cancelled => Ended::Stopped,
                            Verdict::Failed => Ended::Failed,
                            _ => Ended::Done,
                        });
                        if done.plan.is_none() {
                            self.say(report.to_string());
                        }
                    }
                    Err(error) if here => {
                        let reply = self.live_reply.take().unwrap_or_default();
                        self.keep_interrupted_reply(session, reply).await;
                        if *error == AgentError::Cancelled.to_string() {
                            self.show_error(error.clone());
                        } else {
                            self.show_error(format!("/verify: {error}"));
                        }
                    }
                    _ => {}
                }
                if let Some(plan) = done.plan {
                    let result = result.map(|(report, _)| report).map_err(String::as_str);
                    self.plan_verdict(plan, result).await?;
                }
            }
        }
        Ok(())
    }

    fn ask(&mut self, text: String, question: Question) {
        self.verify.waiting.push_back(Dialog {
            question,
            text,
            scroll: 0,
            max_scroll: Cell::new(0),
            quiet_since: Instant::now(),
        });
        self.verify_tick();
    }

    /// Show a question once nothing else is being asked, and close one that
    /// nobody waits for.
    pub(super) fn verify_tick(&mut self) {
        let open = |d: &Dialog| match &d.question {
            Question::Ask(reply) => !reply.is_closed(),
            _ => true,
        };
        if !self.verify.dialog.as_ref().is_some_and(open) {
            if self.verify.dialog.take().is_some() && self.mode == AppMode::Verify {
                self.mode = AppMode::Chat;
            }
            self.verify.waiting.retain(open);
            self.verify.dialog = self.verify.waiting.pop_front();
        }
        // Not over a screen or a text the user is busy with.
        let free = self.approvals.is_empty() && self.confirm.is_none();
        if self.mode == AppMode::Chat && self.input_is_blank() && free {
            if let Some(dialog) = &mut self.verify.dialog {
                dialog.quiet_since = Instant::now();
                self.mode = AppMode::Verify;
            }
        }
    }

    pub(super) async fn handle_verify_key(&mut self, event: KeyEvent) -> Result<()> {
        // Not either what answered a permission request just before.
        let quiet_keys = self.review_ready;
        let Some(dialog) = &mut self.verify.dialog else {
            return self.switch_mode(AppMode::Chat).await;
        };
        let max = dialog.max_scroll.get();
        let answer = match event.code {
            KeyCode::Up => {
                dialog.scroll = dialog.scroll.saturating_sub(1);
                return Ok(());
            }
            KeyCode::Down => {
                dialog.scroll = (dialog.scroll + 1).min(max);
                return Ok(());
            }
            KeyCode::PageUp => {
                dialog.scroll = dialog.scroll.saturating_sub(10);
                return Ok(());
            }
            KeyCode::PageDown => {
                dialog.scroll = (dialog.scroll + 10).min(max);
                return Ok(());
            }
            _ if keymap::RUN_ONCE.pressed(&event) => TrustAnswer::Once,
            _ if keymap::TRUST.pressed(&event) && !matches!(dialog.question, Question::Init(_)) => {
                TrustAnswer::Project
            }
            _ if keymap::NOT_NOW.pressed(&event) => TrustAnswer::No,
            _ if keys::is_cancel(&event) => TrustAnswer::No,
            _ => {
                dialog.quiet_since = Instant::now();
                return Ok(());
            }
        };
        if matches!(event.code, KeyCode::Char(_)) {
            let quiet = std::mem::replace(&mut dialog.quiet_since, Instant::now());
            if quiet.elapsed() < TYPING || !quiet_keys {
                return Ok(());
            }
        }
        // `/verify trust` has nothing to run once.
        if matches!(dialog.question, Question::Trust(..)) && answer == TrustAnswer::Once {
            return Ok(());
        }
        let question = self.verify.dialog.take().map(|d| d.question);
        self.switch_mode(AppMode::Chat).await?;
        let verifier = self.agent_service.verifier();
        match question {
            Some(Question::Ask(reply)) => reply.send(answer),
            _ if answer == TrustAnswer::No => self.say("Nothing was changed."),
            Some(Question::Trust(request, shown)) => {
                self.say(if hashes(&request) != shown {
                    "A check changed meanwhile; look again.".to_string()
                } else {
                    match verifier.trust(&request.checks).await {
                        Ok(()) => "Trusted. A changed command asks again.".to_string(),
                        Err(e) => format!("Could not store the trust: {e:#}"),
                    }
                });
            }
            Some(Question::Init(proposal)) => {
                self.say(match proposal.commit(verifier.root()) {
                    Ok(files) => format!(
                        "Written: {}. `/verify trust` lets the checks run.",
                        files.join(", ")
                    ),
                    Err(e) => format!("Not written: {e:#}"),
                });
            }
            None => {}
        }
        self.verify_tick();
        Ok(())
    }

    /// The checks that are running, under the transcript.
    pub(super) fn verify_progress(&self) -> Vec<Line<'static>> {
        let t = &self.theme;
        let mut lines = self.verify.running.lines(t);
        if self.verify.dialog.is_some() && self.mode == AppMode::Chat {
            let text = "A question about the checks waits: send or clear your text to see it.";
            lines.push(Line::styled(text, t.fg(t.warning)));
        }
        lines
    }

    /// Whether checks run by now, not the model.
    pub(super) fn checking(&self) -> bool {
        self.verify.running.waiting || self.verify.running.now.is_some()
    }

    pub(super) fn clear_verify_progress(&mut self) {
        self.verify.running = Running::default();
    }
}

impl Running {
    fn note(&mut self, event: Event) {
        self.waiting = matches!(event, Event::Waiting);
        match event {
            Event::Waiting => {}
            Event::Started { id, index, total } => {
                if index == 1 {
                    self.finished.clear();
                }
                self.total = total;
                self.now = Some((id, Instant::now()));
            }
            Event::Finished(result) => {
                self.now = None;
                self.finished.push(format!(
                    "  {} {:<14} {}",
                    result.outcome.mark(),
                    result.check_id,
                    seconds(result.duration_ms)
                ));
            }
            Event::Correcting { attempt, max } => {
                *self = Self {
                    correction: Some((attempt, max)),
                    ..Default::default()
                };
            }
        }
    }

    fn lines(&self, t: &Theme) -> Vec<Line<'static>> {
        let mut head = Vec::new();
        if self.waiting {
            head.push("waiting for another verification".to_string());
        } else if self.total > 0 {
            head.push(format!("{} of {}", self.finished.len(), self.total));
        }
        if let Some((attempt, max)) = self.correction {
            head.push(format!("correction {attempt}/{max}"));
        }
        if head.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![Line::styled(
            format!("Checks  {}", head.join(" · ")),
            t.bold(t.accent_soft),
        )];
        let finished = self.finished.iter().cloned();
        lines.extend(finished.map(|line| Line::styled(line, t.text())));
        if let Some((id, since)) = &self.now {
            let ms = u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX);
            lines.push(Line::styled(
                format!("  ▸ {id:<14} {}", seconds(ms)),
                t.muted(),
            ));
        }
        lines
    }
}

fn hashes(request: &TrustRequest) -> Vec<String> {
    let hash = |c: &crate::verification::Check| c.hash(&request.root);
    request.checks.iter().map(hash).collect()
}

fn trust_text(request: &TrustRequest) -> String {
    format!("{}\n\n{TRUST_WARNING}", request.describe().join("\n"))
}

pub(super) fn render(f: &mut Frame, app: &App, area: Rect) {
    let Some(dialog) = &app.verify.dialog else {
        return;
    };
    let t = &app.theme;
    let (question, keys) = match dialog.question {
        Question::Ask(_) => (
            "Run these checks?",
            "y once   t trust in this project   n not now",
        ),
        Question::Trust(..) => ("Trust these checks in this project?", "t trust   n no"),
        Question::Init(_) => ("Write .crustly/verification.toml?", "y yes   n no"),
    };
    // The question and the keys keep their rows.
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    f.render_widget(Line::styled(question, t.bold(t.warning)), head);
    f.render_widget(Line::styled(keys, t.fg(t.accent)), foot);
    // Hidden characters are written out: what is trusted is what is read.
    let rows = wrap(&dialog.text, body.width.max(1) as usize);
    let max = rows.len().saturating_sub(body.height as usize);
    dialog.max_scroll.set(max);
    let shown = rows.into_iter().skip(dialog.scroll.min(max));
    let shown: Vec<Line> = shown
        .take(body.height as usize)
        .map(|row| Line::styled(row, t.text()))
        .collect();
    f.render_widget(Paragraph::new(shown), body);
}

#[cfg(all(test, unix))]
mod tests;

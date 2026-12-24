//! `/architect`: a proposal from request to report in the TUI
//! (docs/architect-editor.md §7.1). The workflow itself is in
//! `llm::agent::architect`; here are its command, review and events.

use super::app::{App, Ended};
use super::chat_mode::{ModeReason, RequestMode};
use super::events::{AppMode, TuiEvent};
use super::keymap;
use super::render::list::Item;
use super::review::{self, Position};
use crate::llm::agent::architect::{
    Approval, Control, Outcome, Proposed, Report, Workflow, WorkflowError, NO_DISCUSSION,
};
use crate::llm::agent::authorization::Approving;
use crate::llm::agent::handoff::ask_exchanges;
use crate::llm::agent::proposal::{content_hash, is_sensitive};
use crate::llm::agent::ChatMode;
use crate::plan::{PlanDocument, PlanStatus, RoleUsage};
use anyhow::Result;
use crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::Frame;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use uuid::Uuid;

/// Starts a request for changes to the proposal on screen.
const REVISE: &str = "--revise";

/// Starts from what was discussed in Ask.
const FROM_CHAT: &str = "--from-chat";

/// The text after `option`, when `request` starts with it.
fn after<'a>(request: &'a str, option: &str) -> Option<&'a str> {
    let rest = request.strip_prefix(option)?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

/// The proposal under review.
#[derive(Debug, Clone)]
pub struct ProposalView {
    plan: PlanDocument,
    /// The hash of what is on screen; an approval names it.
    hash: String,
    /// Files that changed since; the user then decides again.
    stale: Vec<String>,
    position: Position,
}

/// What the workflow, in the background, tells the event loop.
#[derive(Debug, Clone)]
pub enum ArchitectEvent {
    Progress(String),
    Proposed(Box<PlanDocument>),
    /// The architect answered instead of proposing.
    Answer(String),
    /// The files of the proposal changed: approve anyway?
    Stale(Vec<String>),
    Applied(Box<Report>),
    Failed(String),
    Cancelled,
}

impl From<WorkflowError> for ArchitectEvent {
    fn from(error: WorkflowError) -> Self {
        match error {
            WorkflowError::Cancelled => Self::Cancelled,
            WorkflowError::Stale(files) => Self::Stale(files),
            error => Self::Failed(error.to_string()),
        }
    }
}

/// What to run in the background.
enum Job {
    Propose(String),
    /// From the Ask discussion, with the text of the command.
    FromChat(String),
    Revise(Uuid, String),
    /// Approve what was on screen, or continue it, then apply it.
    Apply {
        id: Uuid,
        hash: String,
        resume: bool,
        allow_stale: bool,
    },
}

impl App {
    /// `/architect [request]`.
    pub(super) async fn architect_command(&mut self, command: &str) -> Result<()> {
        let request = command["/architect".len()..].trim();
        if request.is_empty() {
            if !self.open_proposal().await? {
                self.say(
                    "No proposal in this session. `/architect <request>` has an architect design \
                     a change for your review; an editor applies it once you approve. The \
                     architect sees the project and your request, not this conversation, so \
                     say everything it needs. After a discussion in Ask, `/architect --from-chat` \
                     gives it a brief of that discussion instead.",
                );
            }
            return Ok(());
        }
        let job = if let Some(changes) = after(request, REVISE) {
            let Some(plan) = self.newest_proposal().await else {
                self.say("There is no proposal to revise.");
                return Ok(());
            };
            if changes.is_empty() {
                self.say("Say what to change: `/architect --revise <changes>`.");
                return Ok(());
            }
            Job::Revise(plan.id, changes.to_string())
        } else if let Some(text) = after(request, FROM_CHAT) {
            if !self.has_discussion().await? {
                self.say(NO_DISCUSSION);
                return Ok(());
            }
            Job::FromChat(text.to_string())
        } else {
            Job::Propose(request.to_string())
        };
        self.start_architect(job, Some(command));
        Ok(())
    }

    /// Whether the session holds an Ask answer to start from.
    async fn has_discussion(&self) -> Result<bool> {
        let Some(session) = self.current_session.as_ref().map(|s| s.id) else {
            return Ok(false);
        };
        let messages = self
            .message_service
            .list_messages_for_session(session)
            .await?;
        Ok(!ask_exchanges(&messages).is_empty())
    }

    async fn newest_proposal(&self) -> Option<PlanDocument> {
        let session = self.current_session.as_ref()?.id;
        match self.plan_service.newest_proposal(session).await {
            Ok(plan) => plan,
            Err(e) => {
                tracing::warn!("Could not read the session's proposal: {e:#}");
                None
            }
        }
    }

    /// Show the session's current proposal. Whether there is one.
    pub(super) async fn open_proposal(&mut self) -> Result<bool> {
        let Some(plan) = self.newest_proposal().await else {
            return Ok(false);
        };
        self.show_proposal(plan).await?;
        Ok(true)
    }

    async fn show_proposal(&mut self, plan: PlanDocument) -> Result<()> {
        self.proposal = Some(ProposalView {
            // What is rendered, not what the row says it is.
            hash: content_hash(&plan),
            plan,
            stale: Vec::new(),
            position: Position::default(),
        });
        self.switch_mode(AppMode::Proposal).await
    }

    /// Whether `Ctrl+P` should show the proposal rather than the plan: the
    /// one that waits for approval, else the one touched last.
    pub(super) async fn proposal_is_newer(&self) -> bool {
        if self.executing_plan {
            return false;
        }
        match (self.newest_proposal().await, &self.current_plan) {
            (Some(proposal), Some(plan)) => {
                let waits = |plan: &PlanDocument| plan.status == PlanStatus::PendingApproval;
                match (waits(&proposal), waits(plan)) {
                    (true, false) => true,
                    (false, true) => false,
                    _ => proposal.updated_at >= plan.updated_at,
                }
            }
            (proposal, None) => proposal.is_some(),
            (None, _) => false,
        }
    }

    /// Mention a proposal the session left open, when it is loaded.
    pub(super) async fn announce_open_proposal(&mut self) {
        let Some(plan) = self.newest_proposal().await else {
            return;
        };
        let running = self.is_processing;
        let what = match plan.status {
            PlanStatus::PendingApproval => "waits for your approval",
            PlanStatus::Approved | PlanStatus::InProgress if !running => {
                "was interrupted and can be continued"
            }
            _ => return,
        };
        self.say(format!(
            "The proposal '{}' {what}. `/architect` opens it.",
            plan.title
        ));
    }

    fn start_architect(&mut self, job: Job, shown: Option<&str>) {
        let Some(session) = self.current_session.as_ref().map(|s| s.id) else {
            return;
        };
        if self.executing_plan || self.is_busy() {
            self.notify("Wait for the answer, or press Esc to stop it");
            return;
        }
        if let Some(command) = shown {
            self.show_user_message(command);
            let images = self.pending_images().len();
            if images > 0 {
                self.say(format!(
                    "`/architect` takes no images: {} still attached, for your next message.",
                    if images == 1 {
                        "1 image is".to_string()
                    } else {
                        format!("{images} images are")
                    }
                ));
            }
        }
        let revise = Arc::new(AtomicBool::new(false));
        let sender = self.event_sender();
        let progress = sender.clone();
        let (changes, mut changed) = tokio::sync::mpsc::unbounded_channel();
        let control = Control {
            revise: revise.clone(),
            changes: Some(changes),
            progress: Arc::new(move |line| {
                let event = ArchitectEvent::Progress(line);
                let _ = progress.send(TuiEvent::Architect(session, event));
            }),
            ..Default::default()
        };
        // Its own authority, whatever the session's mode: the editor holds an
        // approval, and the architect is read-only.
        self.request_mode = matches!(job, Job::Apply { .. }).then_some(RequestMode {
            mode: ChatMode::Code,
            why: ModeReason::Proposal,
        });
        self.is_processing = true;
        self.processing_session = Some(session);
        self.processing_started = Some(std::time::Instant::now());
        self.error_message = None;
        self.runs.insert(session, control.cancel.clone());
        self.architect_revise = revise;

        let workflow = Workflow::new(self.agent_service.clone(), &self.config.architect);
        let files = sender.clone();
        tokio::spawn(async move {
            while let Some(event) = changed.recv().await {
                let _ = files.send(TuiEvent::Agent(session, event));
            }
        });
        tokio::spawn(async move {
            let event = run(&workflow, session, job, &control)
                .await
                .unwrap_or_else(ArchitectEvent::from);
            let _ = sender.send(TuiEvent::Architect(session, event));
        });
    }

    /// Handle what the background workflow reports.
    pub(super) async fn architect_event(
        &mut self,
        session: Uuid,
        event: ArchitectEvent,
    ) -> Result<()> {
        let here = self.current_session.as_ref().map(|s| s.id) == Some(session);
        if let ArchitectEvent::Progress(line) = event {
            if here {
                self.say(line);
            }
            return Ok(());
        }
        // Everything else ends the run. What it led to is in the database,
        // so another session on screen loses nothing.
        if self.processing_session == Some(session) {
            self.processing_session = None;
        }
        self.runs.remove(&session);
        if matches!(
            event,
            ArchitectEvent::Cancelled | ArchitectEvent::Failed(_) | ArchitectEvent::Stale(_)
        ) {
            self.stop_queue(session);
        }
        self.refresh_branch();
        if !here {
            return Ok(());
        }
        self.end_reply(match event {
            ArchitectEvent::Cancelled => Ended::Stopped,
            ArchitectEvent::Failed(_) | ArchitectEvent::Stale(_) => Ended::Failed,
            _ => Ended::Done,
        });
        match event {
            ArchitectEvent::Progress(_) => {}
            ArchitectEvent::Proposed(plan) => {
                let usage = plan
                    .architect
                    .as_ref()
                    .map(|m| m.usage.clone())
                    .unwrap_or_default();
                let text = format!(
                    "The proposal '{}' is ready: {} step(s). Nothing was edited yet. Ctrl+P or \
                     `/architect` opens it.",
                    plan.title,
                    plan.tasks.len()
                );
                self.say_with_cost(text, &usage);
                // Not over a screen or a draft the user is busy with.
                if self.mode == AppMode::Chat && self.input_is_blank() {
                    self.show_proposal(*plan).await?;
                }
            }
            ArchitectEvent::Answer(text) => {
                self.say(format!(
                    "The architect made no proposal. It says:\n\n{text}"
                ));
            }
            ArchitectEvent::Stale(files) => {
                if !self.open_proposal().await? {
                    return Ok(());
                }
                if let Some(view) = &mut self.proposal {
                    view.stale = files;
                }
            }
            ArchitectEvent::Applied(report) => {
                self.say_with_cost(report.to_string(), &report.editor);
                if report.outcome == Outcome::Completed {
                    self.offer_commit(session);
                } else if !report.changed.is_empty() && self.agent_service.git().is_some() {
                    self.say("`/git undo` takes back what the editor changed.");
                }
                if report.outcome == Outcome::Revise {
                    self.ask_for_changes("").await?;
                }
            }
            ArchitectEvent::Failed(error) => {
                self.tell_error(format!("Architect/Editor: {error}"));
            }
            ArchitectEvent::Cancelled => self.say("Architect/Editor: cancelled."),
        }
        Ok(())
    }

    /// Let the user type what to change.
    async fn ask_for_changes(&mut self, changes: &str) -> Result<()> {
        self.switch_mode(AppMode::Chat).await?;
        self.prefill(&format!("/architect {REVISE} {changes}"));
        self.notify("Say what to change, then press Enter".to_string());
        Ok(())
    }

    /// Stop the editor from an approval prompt, to have the proposal revised.
    pub(super) fn stop_and_revise(&mut self, session: Uuid) {
        self.architect_revise.store(true, Ordering::SeqCst);
        self.cancel_run(session);
    }

    /// Keys of the review.
    pub(super) async fn handle_proposal_key(&mut self, event: KeyEvent) -> Result<()> {
        if self.proposal.is_none() {
            return self.switch_mode(AppMode::Chat).await;
        }
        if keymap::BACK.pressed(&event) {
            self.proposal = None;
            return self.switch_mode(AppMode::Chat).await;
        }
        if self.letter_for_the_draft(&event) {
            return Ok(());
        }
        let Some(view) = &mut self.proposal else {
            return Ok(());
        };
        if view.position.moves(&event, view.plan.tasks.len() + 1) {
            return Ok(());
        }
        let (id, hash, status) = (view.plan.id, view.hash.clone(), view.plan.status.clone());
        let stale = view.stale.join(", ");
        if self.processing_session == Some(view.plan.session_id) {
            return Ok(());
        }
        if keymap::APPROVE.pressed(&event) {
            // Files changed: another key than the first time, so that a
            // second press out of impatience does not decide this.
            if stale.is_empty() {
                self.approve_proposal(id, hash, false).await?;
            }
        } else if keymap::GO_ON.pressed(&event) {
            if !stale.is_empty() {
                self.approve_proposal(id, hash, true).await?;
            }
        } else if keymap::REJECT.pressed(&event) {
            let workflow = Workflow::new(self.agent_service.clone(), &self.config.architect);
            match workflow.reject(id).await {
                Ok(()) => {
                    self.say("Proposal rejected.");
                    self.proposal = None;
                    self.switch_mode(AppMode::Chat).await?;
                }
                Err(e) => self.tell_error(e.to_string()),
            }
        } else if keymap::CHANGE.pressed(&event)
            && (status == PlanStatus::Failed || !status.is_terminal())
        {
            let changes = if stale.is_empty() {
                String::new()
            } else {
                format!("These files changed since: {stale}. Bring the proposal up to date.")
            };
            self.ask_for_changes(&changes).await?;
        }
        Ok(())
    }

    async fn approve_proposal(&mut self, id: Uuid, hash: String, allow_stale: bool) -> Result<()> {
        let Some(view) = &self.proposal else {
            return Ok(());
        };
        let resume = match view.plan.status {
            PlanStatus::PendingApproval => false,
            PlanStatus::Approved | PlanStatus::InProgress | PlanStatus::Failed => true,
            _ => {
                self.notify(format!(
                    "This proposal is {} and cannot be approved",
                    view.plan.status
                ));
                return Ok(());
            }
        };
        self.proposal = None;
        self.switch_mode(AppMode::Chat).await?;
        self.start_architect(
            Job::Apply {
                id,
                hash,
                resume,
                allow_stale,
            },
            None,
        );
        Ok(())
    }

    fn say_with_cost(&mut self, text: String, usage: &RoleUsage) {
        self.say(text);
        if let Some(message) = self.messages.last_mut() {
            let tokens = usage.input_tokens.saturating_add(usage.output_tokens);
            message.cost = Some(usage.cost);
            message.token_count = Some(i32::try_from(tokens).unwrap_or(i32::MAX));
        }
    }
}

async fn run(
    workflow: &Workflow,
    session: Uuid,
    job: Job,
    control: &Control,
) -> std::result::Result<ArchitectEvent, WorkflowError> {
    let proposed = match job {
        Job::Propose(request) => workflow.propose(session, &request, control).await?,
        Job::FromChat(text) => workflow.propose_from_chat(session, &text, control).await?,
        Job::Revise(id, changes) => workflow.revise(id, &changes, control).await?,
        Job::Apply {
            id,
            hash,
            resume,
            allow_stale,
        } => {
            let approval: Approval = if resume {
                workflow.resume(id, allow_stale).await?
            } else {
                workflow.approve(id, &hash, allow_stale).await?
            };
            let report = workflow.apply(approval, control).await?;
            return Ok(ArchitectEvent::Applied(Box::new(report)));
        }
    };
    Ok(match proposed {
        Proposed::Proposal(proposal) => ArchitectEvent::Proposed(Box::new(proposal.plan().clone())),
        Proposed::Answer(text) => ArchitectEvent::Answer(text),
    })
}

pub(super) fn render_proposal(f: &mut Frame, app: &App, area: Rect) {
    let Some(view) = &app.proposal else {
        return;
    };
    let (t, plan) = (&app.theme, &view.plan);
    let empty = Default::default();
    let meta = plan.architect.as_ref().unwrap_or(&empty);
    let title = Line::from(vec![
        Span::styled(plan.title.clone(), t.bold(t.text)),
        Span::styled(format!("  revision {}", meta.revision), t.muted()),
    ]);
    let mut body = Vec::new();
    if !meta.usage.model.is_empty() {
        let cost = match meta.usage.cost {
            0.0 => String::new(),
            cost => format!(", ${cost:.4}"),
        };
        body.push(Line::styled(
            format!("By {}{cost}", meta.usage.model),
            t.muted(),
        ));
    }
    let mut sensitive: Vec<String> = Vec::new();
    for file in plan.tasks.iter().flat_map(|task| &task.files) {
        if is_sensitive(&file.path) && !sensitive.contains(&file.path) {
            sensitive.push(file.path.clone());
        }
    }
    if !sensitive.is_empty() {
        body.push(Line::styled(
            "! These files can run code later or change permissions:",
            t.bold(t.warning),
        ));
        let sensitive = sensitive.iter();
        body.extend(sensitive.map(|file| Line::styled(format!("- {file}"), t.fg(t.warning))));
    }
    if !meta.request.trim().is_empty() {
        body.push(review::heading(app, "Request"));
        body.extend(review::prose(app, &meta.request));
    }
    if !plan.description.trim().is_empty() {
        body.push(review::heading(app, "Summary"));
        body.extend(review::prose(app, &plan.description));
    }
    body.extend(review::files(app, &plan.tasks));
    for (title, entries) in [
        ("Open questions", &meta.open_questions),
        ("Assumptions", &meta.assumptions),
        ("Out of scope", &meta.out_of_scope),
        ("Risks", &plan.risks),
        ("Suggested checks (not run)", &meta.suggested_checks),
        ("Warnings", &meta.warnings),
    ] {
        body.extend(review::section(app, title, entries));
    }
    let mut items = vec![Item {
        lines: vec![title],
        body,
        ..Default::default()
    }];
    let tasks = plan.tasks.iter();
    items.extend(tasks.map(|task| review::task_item(app, plan, task)));

    let mut foot = Vec::new();
    if app.processing_session == Some(plan.session_id) {
        foot.push(Line::styled("Running.", t.muted()));
    } else if !view.stale.is_empty() {
        foot.push(Line::styled(
            format!("! Changed since the proposal: {}", view.stale.join(", ")),
            t.bold(t.warning),
        ));
        foot.push(review::permission(app, plan, Approving::Proposal));
        foot.push(review::actions(
            app,
            &[
                (keymap::CHANGE, "bring it up to date"),
                (keymap::GO_ON, "go on anyway"),
                (keymap::REJECT, "reject"),
            ],
        ));
    } else {
        let approve = match plan.status {
            PlanStatus::PendingApproval => Some("approve"),
            PlanStatus::Approved | PlanStatus::InProgress | PlanStatus::Failed => Some("continue"),
            _ => None,
        };
        if let Some(approve) = approve {
            foot.push(review::permission(app, plan, Approving::Proposal));
            foot.push(review::actions(
                app,
                &[
                    (keymap::APPROVE, approve),
                    (keymap::REJECT, "reject"),
                    (keymap::CHANGE, "ask for changes"),
                ],
            ));
        }
    }
    review::render(f, app, area, &view.position, items, foot);
}

impl App {
    /// The proposal on screen.
    pub(super) fn proposed_plan(&self) -> Option<&PlanDocument> {
        self.proposal.as_ref().map(|view| &view.plan)
    }
}

#[cfg(test)]
mod tests;

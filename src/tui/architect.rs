//! `/architect`: a proposal from request to report in the TUI
//! (docs/architect-editor.md §7.1). The workflow itself is in
//! `llm::agent::architect`; here are its command, review and events.

use super::app::App;
use super::chat_mode::{ModeReason, RequestMode};
use super::events::{keys, AppMode, TuiEvent};
use crate::llm::agent::architect::{
    review_text, Approval, Control, Outcome, Proposed, Report, Workflow, WorkflowError,
    NO_DISCUSSION,
};
use crate::llm::agent::handoff::ask_exchanges;
use crate::llm::agent::proposal::content_hash;
use crate::llm::agent::ChatMode;
use crate::plan::{PlanDocument, PlanStatus, RoleUsage};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;
use std::cell::Cell;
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
    scroll: usize,
    max_scroll: Cell<usize>,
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
            scroll: 0,
            max_scroll: Cell::new(0),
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
            "🏛 The proposal '{}' {what}. `/architect` opens it.",
            plan.title
        ));
    }

    fn start_architect(&mut self, job: Job, shown: Option<&str>) {
        let Some(session) = self.current_session.as_ref().map(|s| s.id) else {
            return;
        };
        if self.executing_plan || self.processing_session == Some(session) {
            self.error_message =
                Some("⏳ Wait for the current request to finish, or cancel it.".to_string());
            return;
        }
        if let Some(command) = shown {
            self.show_user_message(command);
            let images = self.pending_images().len();
            if images > 0 {
                self.say(format!(
                    "📎 `/architect` takes no images: {} still attached, for your next message.",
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
        let control = Control {
            revise: revise.clone(),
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
        self.request_cancel = Some(control.cancel.clone());
        self.architect_revise = revise;

        let workflow = Workflow::new(self.agent_service.clone(), &self.config.architect);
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
            self.request_cancel = None;
        }
        if !here {
            return Ok(());
        }
        self.is_processing = false;
        match event {
            ArchitectEvent::Progress(_) => {}
            ArchitectEvent::Proposed(plan) => {
                let usage = plan
                    .architect
                    .as_ref()
                    .map(|m| m.usage.clone())
                    .unwrap_or_default();
                let text = format!(
                    "🏛 Proposal '{}' is ready: {} step(s). Nothing was edited yet. Ctrl+P or \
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
                    "🏛 The architect made no proposal. It says:\n\n{text}"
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
                    self.ask_for_changes().await?;
                }
            }
            ArchitectEvent::Failed(error) => {
                self.show_error(format!("Architect/Editor: {error}"));
            }
            ArchitectEvent::Cancelled => self.say("Architect/Editor: cancelled."),
        }
        Ok(())
    }

    /// Let the user type what to change.
    async fn ask_for_changes(&mut self) -> Result<()> {
        self.switch_mode(AppMode::Chat).await?;
        self.set_input_text(&format!("/architect {REVISE} "));
        self.notify("Say what to change, then press Enter".to_string());
        Ok(())
    }

    /// Stop the editor from an approval prompt, to have the proposal revised.
    pub(super) fn stop_and_revise(&mut self) {
        self.architect_revise.store(true, Ordering::SeqCst);
        self.cancel_request();
    }

    /// Keys of the review.
    pub(super) async fn handle_proposal_key(&mut self, event: KeyEvent) -> Result<()> {
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        let Some(view) = &mut self.proposal else {
            return self.switch_mode(AppMode::Chat).await;
        };
        if keys::is_cancel(&event) {
            self.proposal = None;
            return self.switch_mode(AppMode::Chat).await;
        }
        let max = view.max_scroll.get();
        let (id, hash, status) = (view.plan.id, view.hash.clone(), view.plan.status.clone());
        let stale = !view.stale.is_empty();
        let running = self.processing_session == Some(view.plan.session_id);
        let can_revise = !running && (status == PlanStatus::Failed || !status.is_terminal());
        match event.code {
            KeyCode::Up => view.scroll = view.scroll.saturating_sub(1),
            KeyCode::Down => view.scroll = (view.scroll + 1).min(max),
            KeyCode::PageUp => view.scroll = view.scroll.saturating_sub(10),
            KeyCode::PageDown => view.scroll = (view.scroll + 10).min(max),
            _ if running => {}
            KeyCode::Char('a') if ctrl && !stale => self.approve_proposal(id, hash, false).await?,
            // Another key than the first time: a second Ctrl+A out of
            // impatience must not decide this.
            KeyCode::Char('y') if stale => self.approve_proposal(id, hash, true).await?,
            KeyCode::Char('r') if ctrl => {
                let workflow = Workflow::new(self.agent_service.clone(), &self.config.architect);
                match workflow.reject(id).await {
                    Ok(()) => {
                        self.say("Proposal rejected.");
                        self.proposal = None;
                        self.switch_mode(AppMode::Chat).await?;
                    }
                    Err(e) => self.error_message = Some(e.to_string()),
                }
            }
            // Terminals without the enhanced protocol send Ctrl+I as Tab.
            KeyCode::Char('i') if ctrl && can_revise => self.ask_for_changes().await?,
            KeyCode::Tab if can_revise => self.ask_for_changes().await?,
            KeyCode::Enter if stale && can_revise => {
                let files = view.stale.join(", ");
                self.ask_for_changes().await?;
                self.set_input_text(&format!(
                    "/architect {REVISE} These files changed since: {files}. Bring the proposal \
                     up to date."
                ));
            }
            _ => {}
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
                self.error_message = Some(format!(
                    "This proposal is {} and cannot be approved.",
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
    let running = app.processing_session == Some(view.plan.session_id);
    let paragraph = Paragraph::new(review_lines(view, running))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" 🏛 PROPOSAL ")
                .border_style(Style::default().fg(Color::Cyan)),
        )
        .wrap(Wrap { trim: false });
    let height = paragraph.line_count(area.width.saturating_sub(2)) + 2;
    view.max_scroll
        .set(height.saturating_sub(area.height as usize));
    let scroll = view.scroll.min(view.max_scroll.get());
    f.render_widget(
        paragraph.scroll((u16::try_from(scroll).unwrap_or(u16::MAX), 0)),
        area,
    );
}

fn review_lines(view: &ProposalView, running: bool) -> Vec<Line<'static>> {
    let colored =
        |text: &str, color| Line::from(Span::styled(text.to_string(), Style::default().fg(color)));
    let mut lines: Vec<Line> = review_text(&view.plan)
        .lines()
        .map(|line| match line.trim_start_matches('#') {
            title if title.len() < line.len() => Line::from(Span::styled(
                title.trim().to_string(),
                Style::default()
                    .fg(if title.contains('⚠') {
                        Color::Yellow
                    } else {
                        Color::Cyan
                    })
                    .add_modifier(Modifier::BOLD),
            )),
            _ => Line::from(line.to_string()),
        })
        .collect();
    lines.push(Line::from(""));
    if !view.stale.is_empty() {
        lines.push(colored("⚠ Changed since the proposal:", Color::Yellow));
        for file in &view.stale {
            lines.push(colored(&format!("  • {file}"), Color::Yellow));
        }
        lines.push(colored(
            "[Enter] Revise   [Y] Go on anyway   [Ctrl+R] Reject   [Esc] Close",
            Color::Green,
        ));
        return lines;
    }
    lines.push(colored(
        match view.plan.status {
            _ if running => "Running. [Esc] Close",
            PlanStatus::PendingApproval => {
                "[Ctrl+A] Approve: edits to these files then run without asking   \
                 [Ctrl+R] Reject   [Tab] Request changes   [Esc] Close"
            }
            PlanStatus::Approved | PlanStatus::InProgress | PlanStatus::Failed => {
                "[Ctrl+A] Continue from the first unfinished step   [Tab] Request changes   \
                 [Esc] Close"
            }
            _ => "[Esc] Close",
        },
        Color::Green,
    ));
    lines
}

#[cfg(test)]
mod tests;

//! Messages typed while a reply is in progress (docs/tui-redesign.md §5.4).
//! Each session has its own, and they leave one at a time, in order, while
//! the session is open.

use super::app::{plain_textarea, App};
use super::events::AppMode;
use crate::attachments::PendingAttachment;
use crate::llm::agent::ChatMode;
use anyhow::Result;
use std::collections::VecDeque;
use uuid::Uuid;

/// The waiting messages of a session.
#[derive(Debug, Default)]
pub(super) struct Queue {
    waiting: VecDeque<Queued>,
    /// The reply they waited for was stopped or failed: they go back to the
    /// input instead of leaving.
    back: bool,
}

#[derive(Debug)]
struct Queued {
    /// What was typed: a message, or a command that sends one.
    text: String,
    images: Vec<PendingAttachment>,
    /// The mode the input showed.
    mode: ChatMode,
}

impl App {
    fn open_session(&self) -> Option<Uuid> {
        self.current_session.as_ref().map(|session| session.id)
    }

    /// How many messages of this session wait.
    pub(super) fn queued(&self) -> usize {
        let queue = self
            .open_session()
            .and_then(|session| self.queues.get(&session));
        queue.map_or(0, |queue| queue.waiting.len())
    }

    /// The images of the messages of `session` that wait.
    pub(super) fn queued_images(&self, session: Uuid) -> impl Iterator<Item = &PendingAttachment> {
        let queue = self.queues.get(&session).into_iter();
        queue.flat_map(|queue| queue.waiting.iter().flat_map(|message| &message.images))
    }

    /// Whether a new message has to wait for what is in progress.
    pub(super) fn must_queue(&self) -> bool {
        self.is_busy() || self.plan_in_progress() || self.queued() > 0
    }

    /// Whether a plan of this session is being carried out. Between two of
    /// its tasks nothing runs.
    pub(super) fn plan_in_progress(&self) -> bool {
        self.open_session()
            .is_some_and(|session| self.plan_runs_in(session))
    }

    /// Whether the plan being carried out is one of `session`.
    pub(super) fn plan_runs_in(&self, session: Uuid) -> bool {
        let plan = self.current_plan.as_ref();
        self.executing_plan && plan.is_none_or(|plan| plan.session_id == session)
    }

    /// Queue what is in the input, with the images attached to it.
    pub(super) fn queue_input(&mut self, text: String) {
        let Some(session) = self.open_session() else {
            return;
        };
        let message = Queued {
            text,
            images: self.take_pending_images(session),
            mode: self.session_mode(),
        };
        let queue = self.queues.entry(session).or_default();
        queue.waiting.push_back(message);
    }

    /// Take the last queued message back to the empty input.
    pub(super) fn edit_last_queued(&mut self) -> bool {
        let Some(session) = self.open_session() else {
            return false;
        };
        let queue = self.queues.get_mut(&session);
        let Some(message) = queue.and_then(|queue| queue.waiting.pop_back()) else {
            return false;
        };
        self.set_input_text(&message.text);
        self.give_back_images(session, message.images);
        true
    }

    /// The reply this session's messages wait for was stopped or failed: they
    /// go back to the input, now or when the session is open again.
    pub(super) fn stop_queue(&mut self, session: Uuid) {
        if self.open_session() == Some(session) {
            self.give_back_queue(session);
        } else if let Some(queue) = self.queues.get_mut(&session) {
            queue.back = true;
        }
    }

    /// Send the next message if nothing holds it. Run
    /// after every event: whatever ended, this follows.
    pub(super) async fn follow_queue(&mut self) -> Result<()> {
        loop {
            let Some(session) = self.open_session() else {
                return Ok(());
            };
            let Some(queue) = self.queues.get_mut(&session) else {
                return Ok(());
            };
            if queue.waiting.is_empty() {
                self.queues.remove(&session);
                return Ok(());
            }
            if queue.back {
                self.give_back_queue(session);
                return Ok(());
            }
            // Approving a plan needs the session for itself.
            let deciding = matches!(
                self.mode,
                AppMode::Plan | AppMode::Proposal | AppMode::GitReview
            );
            if deciding
                || self.confirm.is_some()
                || self.is_busy()
                || self.plan_in_progress()
                || self.attaching()
                || self.asks_about_vision()
            {
                return Ok(());
            }
            let queue = self.queues.get_mut(&session);
            let Some(message) = queue.and_then(|queue| queue.waiting.pop_front()) else {
                return Ok(());
            };
            self.send_queued(session, message).await?;
        }
    }

    async fn send_queued(&mut self, session: Uuid, message: Queued) -> Result<()> {
        let Queued { text, images, mode } = message;
        // The message being written, and its images, are not part of it.
        let draft = std::mem::replace(&mut self.textarea, plain_textarea());
        let of_the_draft = self.take_pending_images(session);
        self.give_back_images(session, images);
        self.error_message = None;
        self.queued_mode = Some(mode);
        let sent = match self.try_handle_slash_command(&text).await {
            Ok(false) => self.send_typed(text.clone(), text).await,
            done => done.map(|_| ()),
        };
        self.queued_mode = None;
        let refused = self.error_message.is_some() && !self.is_busy();
        if sent.is_err() || refused {
            // It is back in the input, or said why it was not sent. The next
            // ones may have counted on it: they come back after it.
            let queue = self.queues.remove(&session).unwrap_or_default();
            for message in queue.waiting {
                self.append_input(&message.text);
                self.add_pending_images(session, message.images);
            }
        }
        if self.input_is_blank() {
            self.textarea = draft;
        } else {
            self.append_input(&draft.lines().join("\n"));
        }
        self.add_pending_images(session, of_the_draft);
        sent
    }

    /// Put `text` after what is in the input, under a blank line.
    fn append_input(&mut self, text: &str) {
        let mut texts = vec![self.input_text(), text.to_string()];
        texts.retain(|text| !text.trim().is_empty());
        self.set_input_text(&texts.join("\n\n"));
    }

    fn give_back_queue(&mut self, session: Uuid) {
        let queue = self.queues.remove(&session).unwrap_or_default();
        if queue.waiting.is_empty() {
            return;
        }
        let draft = self.input_text();
        self.set_input_text("");
        let mut images = Vec::new();
        for message in queue.waiting {
            self.append_input(&message.text);
            images.extend(message.images);
        }
        self.append_input(&draft);
        self.give_back_images(session, images);
    }

    /// The images of every queued message, once none of them can leave.
    pub(super) fn drop_queues(&mut self) -> Vec<PendingAttachment> {
        let queues = std::mem::take(&mut self.queues).into_values();
        let messages = queues.flat_map(|queue| queue.waiting);
        messages.flat_map(|message| message.images).collect()
    }
}

#[cfg(test)]
mod tests;

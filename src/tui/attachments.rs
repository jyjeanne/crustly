//! Images in the TUI (docs/guides/IMAGES_GUIDE.md): `/attach`, `/detach`,
//! `/paste`, `/visual-debug`, the attachments view, and what happens when a
//! message with images is refused.
//!
//! An image waits in `pending`, under its session, until a message takes it.
//! A message that is refused before it was stored gives everything back: the
//! text to the input, the images to `pending`. Reading, decoding and encoding
//! run on blocking tasks, which report through [`ImagesEvent`].

use super::app::{plural, App};
use super::chat_mode::RequestMode;
use super::clipboard::{remote_hint, Clipboard};
use super::events::{keys, AppMode, TuiEvent};
use super::keymap;
use super::theme::Theme;
use crate::attachments::{
    self, AttachError, AttachmentRef, AttachmentStore, PendingAttachment, IMAGE_EXTENSIONS,
};
use crate::config::ImagePreview;
use crate::llm::agent::authorization::RunAuthority;
use crate::llm::agent::images::{ImageRefusal, Refused, VisionKey};
use crate::llm::agent::service::gate;
use crate::llm::agent::visual::{self, VisualMode, VisualRequest};
use crate::llm::agent::{AgentResponse, ChatMode};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::thread::{ResizeRequest, ResizeResponse, ThreadProtocol};
use ratatui_image::StatefulImage;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

/// Smallest area a preview is drawn in; below it, only the details show.
const MIN_PREVIEW: (u16, u16) = (10, 4);

/// The name of an image from the clipboard, which has none.
const PASTED: &str = "pasted.png";

/// A message on its way to the agent.
#[derive(Debug, Clone)]
pub(super) struct Outgoing {
    /// What the user typed, to give back if nothing is sent. Empty when
    /// Crustly wrote the message.
    pub draft: String,
    /// What the transcript shows.
    pub shown: String,
    /// What the model gets.
    pub content: String,
    pub images: Vec<PendingAttachment>,
    /// Those stored for this message alone: deleted if it is not sent, since
    /// `draft` names them.
    made: HashSet<Uuid>,
    pub visual: Option<VisualMode>,
    pub authority: RunAuthority,
    /// Its mode, fixed when the user sent it.
    pub request: RequestMode,
    /// The plan it carries out.
    pub step: crate::git::PlanStep,
}

impl Outgoing {
    /// A message without images that nobody typed.
    pub fn text(content: String, authority: RunAuthority, request: RequestMode) -> Self {
        Self {
            draft: String::new(),
            shown: content.clone(),
            content,
            images: Vec::new(),
            made: HashSet::new(),
            visual: None,
            authority,
            request,
            step: Default::default(),
        }
    }
}

/// A message with images that the agent is working on.
#[derive(Debug)]
struct Flight {
    message: Outgoing,
    /// Its line in the transcript.
    line: Uuid,
}

/// "Does this model read images?", and the message that waits for the answer.
#[derive(Debug)]
struct Question {
    session: Uuid,
    key: VisionKey,
    message: Outgoing,
}

/// The images of the TUI. See the module documentation.
#[derive(Default)]
pub(super) struct Images {
    pending: HashMap<Uuid, Vec<PendingAttachment>>,
    /// The session images are being read for.
    working: Option<Uuid>,
    in_flight: HashMap<Uuid, Flight>,
    question: Option<Question>,
    rows: Vec<Row>,
    selected: usize,
    preview: Preview,
}

/// What the background work on images reports, for a session.
#[derive(Debug, Clone)]
pub enum ImagesEvent {
    Attached(Box<Attached>),
    /// A message was refused because of its images.
    Refused(Box<ImageRefusal>),
    /// How many images already sent the model now in use will get, or not.
    Earlier {
        sent: usize,
        left_out: usize,
    },
    Loaded(Uuid, Once<std::result::Result<StatefulProtocol, String>>),
    Encoded(Once<ResizeResponse>),
}

/// A value on its way to the event loop, taken once.
pub struct Once<T>(Arc<Mutex<Option<T>>>);

impl<T> Once<T> {
    fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> std::fmt::Debug for Once<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Once")
    }
}

/// Where an image to attach comes from.
#[derive(Debug, Clone)]
enum Source {
    File(PathBuf),
    /// One of an earlier message, attached again.
    Sent(AttachmentRef),
    /// Already attached: used as it is.
    Pending(PendingAttachment),
    /// With what to say when it holds no image.
    Clipboard(&'static str),
}

/// A `/visual-debug` waiting for its images.
#[derive(Debug, Clone)]
struct Visual {
    draft: String,
    request: VisualRequest,
}

/// What became of the images to attach.
#[derive(Debug, Clone, Default)]
pub struct Attached {
    images: Vec<PendingAttachment>,
    /// Those of `images` stored by this job.
    made: HashSet<Uuid>,
    /// The others, with the reason.
    refused: Vec<String>,
    visual: Option<Visual>,
    /// The two images of a `compare` have the same pixels.
    identical: bool,
}

/// Read the images and store them. Slow: for a blocking task.
fn attach(
    store: &AttachmentStore,
    clipboard: &dyn Clipboard,
    session: Uuid,
    mut number: u32,
    sources: Vec<Source>,
    visual: Option<Visual>,
) -> Attached {
    let mut done = Attached {
        visual,
        ..Default::default()
    };
    for source in sources {
        let made = match source {
            Source::Pending(image) => {
                done.images.push(image);
                continue;
            }
            Source::File(path) => store
                .ingest(session, number, &path)
                .map_err(|e| e.to_string()),
            Source::Sent(image) => store
                .copy(session, number, &image)
                .map_err(|e| e.to_string()),
            Source::Clipboard(nothing) => match clipboard.image() {
                Ok(Some(pixels)) => store
                    .ingest_pixels(
                        session,
                        number,
                        PASTED,
                        (pixels.width, pixels.height),
                        pixels.rgba,
                    )
                    .map_err(|e| e.to_string()),
                Ok(None) => Err(format!("{nothing}{}", remote_hint())),
                Err(e) => Err(format!(
                    "the clipboard cannot be read: {e}.{}",
                    remote_hint()
                )),
            },
        };
        match made {
            Ok(image) => {
                number += 1;
                done.made.insert(image.reference.id);
                done.images.push(image);
            }
            Err(why) => done.refused.push(why),
        }
    }
    let compare = done
        .visual
        .as_ref()
        .is_some_and(|v| v.request.mode == VisualMode::Compare);
    if let (true, [before, after]) = (compare, done.images.as_slice()) {
        let read = |image: &PendingAttachment| store.read(session, &image.reference);
        done.identical = matches!(
            (read(before), read(after)),
            (Ok(before), Ok(after)) if attachments::image::same_pixels(&before, &after)
        );
    }
    done
}

/// Whether the file picker should attach `path` rather than insert it.
pub(super) fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

impl App {
    fn session_id(&self) -> Option<Uuid> {
        self.current_session.as_ref().map(|s| s.id)
    }

    /// The images the next message of this session takes.
    pub(super) fn pending_images(&self) -> &[PendingAttachment] {
        self.session_id()
            .and_then(|session| self.images.pending.get(&session))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether an image for this session is still being read.
    pub(super) fn attaching(&self) -> bool {
        self.images.working.is_some() && self.images.working == self.session_id()
    }

    /// Whether Enter on an empty input sends something: an image needs no
    /// text.
    pub(super) fn has_images_to_send(&self) -> bool {
        !self.pending_images().is_empty()
    }

    fn images_per_message(&self) -> usize {
        self.config.attachments.images_per_message()
    }

    /// The image `#number` of this session: attached, or else sent.
    async fn image_by_number(&self, session: Uuid, number: u32) -> Result<Option<Source>> {
        let pending = self.pending_images();
        if let Some(image) = pending.iter().find(|i| i.reference.number == number) {
            return Ok(Some(Source::Pending(image.clone())));
        }
        let sent = self.message_service.images_for_session(session).await?;
        let image = sent.into_values().flatten().find(|i| i.number == number);
        Ok(image.map(Source::Sent))
    }

    /// What a word of a command names: `#n`, or a file.
    async fn image_source(
        &self,
        session: Uuid,
        word: &str,
    ) -> Result<std::result::Result<Source, String>> {
        let Some(number) = word.strip_prefix('#').and_then(|n| n.parse().ok()) else {
            let path = self.working_directory.join(attachments::expand_path(word));
            return Ok(Ok(Source::File(path)));
        };
        Ok(match self.image_by_number(session, number).await? {
            Some(Source::Sent(image)) if image.missing => Err(format!(
                "#{number} {}: its stored file is missing",
                image.name
            )),
            Some(source) => Ok(source),
            None => Err(format!("there is no image #{number} in this session")),
        })
    }

    /// The number the next image of a session gets.
    async fn next_image_number(&self, session: Uuid) -> Result<u32> {
        let stored = self
            .message_service
            .highest_attachment_number(session)
            .await?;
        let pending = self.images.pending.get(&session).into_iter().flatten();
        let sending = self.images.in_flight.get(&session);
        let sending = sending.into_iter().flat_map(|f| &f.message.images);
        let highest = pending
            .chain(sending)
            .chain(self.queued_images(session))
            .map(|image| image.reference.number)
            .fold(stored, u32::max);
        Ok(highest + 1)
    }

    /// `/attach [files and #n]`.
    pub(super) async fn attach_command(&mut self, arguments: &str) -> Result<()> {
        let words = match attachments::split_arguments(arguments) {
            Ok(words) => words,
            Err(e) => {
                self.say(format!("! Nothing attached: {e}."));
                return Ok(());
            }
        };
        if words.is_empty() {
            return self.open_images_view().await;
        }
        let Some(session) = self.session_id() else {
            return Ok(());
        };
        let mut sources = Vec::new();
        let mut refused = Vec::new();
        for word in words {
            match self.image_source(session, &word).await? {
                Ok(Source::Pending(image)) => {
                    refused.push(format!("#{} is already attached", image.reference.number));
                }
                Ok(source) => sources.push((word, source)),
                Err(why) => refused.push(why),
            }
        }
        let room = self
            .images_per_message()
            .saturating_sub(self.pending_images().len());
        for (word, _) in sources.drain(room.min(sources.len())..) {
            refused.push(format!("{word}: {}", self.too_many()));
        }
        self.say_refused(&refused);
        let sources = sources.into_iter().map(|(_, source)| source).collect();
        self.start_attaching(sources, None).await?;
        Ok(())
    }

    fn too_many(&self) -> String {
        format!("a message holds at most {}", self.images_per_message())
            + if self.images_per_message() == 1 {
                " image"
            } else {
                " images"
            }
    }

    fn say_refused(&mut self, refused: &[String]) {
        if !refused.is_empty() {
            self.say(format!("! Not attached: {}", refused.join("\n")));
        }
    }

    /// Attach an image chosen in the file picker.
    pub(super) async fn attach_file(&mut self, path: PathBuf) -> Result<()> {
        if self.pending_images().len() >= self.images_per_message() {
            self.error_message = Some(self.too_many());
            return Ok(());
        }
        self.start_attaching(vec![Source::File(path)], None).await?;
        Ok(())
    }

    /// Attach the image of the clipboard. `nothing` is said when it holds
    /// none.
    pub(super) async fn paste_image(&mut self, nothing: &'static str) -> Result<()> {
        if self.pending_images().len() >= self.images_per_message() {
            self.error_message = Some(self.too_many());
            return Ok(());
        }
        self.start_attaching(vec![Source::Clipboard(nothing)], None)
            .await?;
        Ok(())
    }

    /// Read and store images in the background. Whether that started.
    async fn start_attaching(
        &mut self,
        sources: Vec<Source>,
        visual: Option<Visual>,
    ) -> Result<bool> {
        let Some(session) = self.session_id().filter(|_| !sources.is_empty()) else {
            return Ok(false);
        };
        if self.images.working.is_some() {
            self.error_message = Some("Wait until the last image is attached.".to_string());
            return Ok(false);
        }
        let Some(store) = self.attachment_store.clone() else {
            self.error_message = Some(AttachError::NoStorage.to_string());
            return Ok(false);
        };
        let number = self.next_image_number(session).await?;
        self.images.working = Some(session);
        let clipboard = self.clipboard.clone();
        let sender = self.event_sender();
        tokio::spawn(async move {
            let kept = visual.clone();
            let work = tokio::task::spawn_blocking(move || {
                attach(&store, &*clipboard, session, number, sources, visual)
            });
            let attached = work.await.unwrap_or_else(|e| Attached {
                refused: vec![format!("the image could not be read: {e}")],
                visual: kept,
                ..Default::default()
            });
            let event = ImagesEvent::Attached(Box::new(attached));
            let _ = sender.send(TuiEvent::Images(session, event));
        });
        Ok(true)
    }

    /// `/detach [n|all]`.
    pub(super) fn detach_command(&mut self, argument: &str) {
        let Some(session) = self.session_id() else {
            return;
        };
        let pending = self.images.pending.entry(session).or_default();
        let gone: Vec<PendingAttachment> = match argument {
            "" => pending.pop().into_iter().collect(),
            "all" => std::mem::take(pending),
            number => {
                let number = number.strip_prefix('#').unwrap_or(number).parse();
                let place = number
                    .ok()
                    .and_then(|n: u32| pending.iter().position(|i| i.reference.number == n));
                place.map(|i| pending.remove(i)).into_iter().collect()
            }
        };
        if gone.is_empty() {
            self.error_message = Some(match argument {
                "" | "all" => "No image is attached.".to_string(),
                other => format!("No attached image {other}. /detach [n|all]"),
            });
            return;
        }
        self.discard(&gone);
        self.notify(format!("Removed {}", plural(gone.len(), "image")));
    }

    fn discard<'a>(&self, images: impl IntoIterator<Item = &'a PendingAttachment>) {
        if let Some(store) = &self.attachment_store {
            images.into_iter().for_each(|image| store.discard(image));
        }
    }

    /// Delete the images no message took, before quitting. One being sent
    /// may already belong to a message: the next start looks after it.
    pub(super) fn discard_pending(&mut self) {
        let pending = std::mem::take(&mut self.images.pending);
        self.discard(pending.values().flatten());
        let queued = self.drop_queues();
        self.discard(&queued);
        if let Some(question) = self.images.question.take() {
            self.discard(&question.message.images);
        }
    }

    pub(super) fn take_pending_images(&mut self, session: Uuid) -> Vec<PendingAttachment> {
        self.images.pending.remove(&session).unwrap_or_default()
    }

    /// Images a message had, before those attached since.
    pub(super) fn give_back_images(&mut self, session: Uuid, images: Vec<PendingAttachment>) {
        if !images.is_empty() {
            let pending = self.images.pending.entry(session).or_default();
            pending.splice(0..0, images);
        }
    }

    pub(super) fn add_pending_images(&mut self, session: Uuid, images: Vec<PendingAttachment>) {
        if !images.is_empty() {
            self.images
                .pending
                .entry(session)
                .or_default()
                .extend(images);
        }
    }

    /// Send what the user typed as `draft`, with the images attached.
    /// `content` differs for a skill.
    pub(super) async fn send_typed(&mut self, draft: String, content: String) -> Result<()> {
        let request = match self.queued_mode {
            Some(mode) => self.request_in(mode),
            None => RequestMode::session(self.session_mode()),
        };
        self.send_typed_in(draft, content, request).await
    }

    /// The same in the mode the user chose for this message.
    pub(super) async fn send_typed_in(
        &mut self,
        draft: String,
        content: String,
        request: RequestMode,
    ) -> Result<()> {
        if self.attaching() {
            self.error_message = Some("Wait until the image is attached.".to_string());
            self.give_back_draft(&draft);
            return Ok(());
        }
        let too_many = self.pending_images().len() > self.images_per_message();
        if too_many {
            self.error_message = Some(format!("{}: /detach the others.", self.too_many()));
            self.give_back_draft(&draft);
            return Ok(());
        }
        let images = self
            .session_id()
            .map(|session| self.take_pending_images(session))
            .unwrap_or_default();
        self.send(Outgoing {
            draft,
            images,
            ..Outgoing::text(content, RunAuthority::Chat, request)
        })
        .await
    }

    /// Remember a message with images until the agent has answered it.
    pub(super) fn track(&mut self, session: Uuid, message: &Outgoing) {
        if let (false, Some(line)) = (message.images.is_empty(), self.messages.last_mut()) {
            line.attachments = references(&message.images);
            let line = line.id;
            let message = message.clone();
            self.images
                .in_flight
                .insert(session, Flight { message, line });
        }
    }

    /// Put the text of a message that was not sent back in the input, before
    /// anything typed since.
    fn give_back_draft(&mut self, draft: &str) {
        if draft.trim().is_empty() {
            return;
        }
        let typed = self.input_text();
        if typed.trim().is_empty() {
            self.set_input_text(draft);
        } else {
            self.set_input_text(&format!("{draft}\n{typed}"));
        }
    }

    /// Undo everything a message that was not sent took.
    pub(super) fn give_back(&mut self, session: Uuid, message: Outgoing) {
        // What was queued behind it comes after it.
        self.stop_queue(session);
        let Outgoing {
            draft,
            images,
            made,
            ..
        } = message;
        let (made, kept): (Vec<_>, Vec<_>) = images
            .into_iter()
            .partition(|image| made.contains(&image.reference.id));
        self.discard(&made);
        self.give_back_images(session, kept);
        if self.session_id() == Some(session) {
            self.give_back_draft(&draft);
        }
    }

    /// The message with images that failed, if it was never stored. Its line
    /// is taken out of the transcript.
    pub(super) async fn unsent(&mut self, session: Uuid) -> Option<Outgoing> {
        let Flight { message, line } = self.images.in_flight.remove(&session)?;
        // Not readable: assume that it was stored, so as not to delete the
        // image of a message.
        let stored = self
            .message_service
            .images_for_session(session)
            .await
            .ok()?;
        let ours = |id: &Uuid| message.images.iter().any(|i| i.reference.id == *id);
        if stored.values().flatten().any(|image| ours(&image.id)) {
            return None;
        }
        self.messages.retain(|m| m.id != line);
        Some(message)
    }

    /// The message was answered. Returns what Crustly adds under the answer
    /// to a `/visual-debug`.
    pub(super) fn answered(&mut self, session: Uuid, response: &AgentResponse) -> Option<String> {
        let message = self.images.in_flight.remove(&session)?.message;
        match message.visual? {
            VisualMode::Fix => {
                let report = response.verification.as_deref();
                let checked = report.and_then(gate::notice).is_some();
                let image = message.images.first()?.reference.number;
                Some(visual::after_fix(checked, image))
            }
            VisualMode::Compare => Some(visual::after_compare(&response.model)),
            VisualMode::Analyze | VisualMode::Diagnose => None,
        }
    }

    pub(super) async fn images_event(&mut self, session: Uuid, event: ImagesEvent) -> Result<()> {
        let here = self.session_id() == Some(session);
        match event {
            ImagesEvent::Attached(attached) => {
                self.images.working = None;
                self.attached(session, here, *attached).await?;
            }
            ImagesEvent::Refused(refusal) => self.refused(session, here, &refusal).await,
            ImagesEvent::Earlier { sent, left_out } if here => {
                let model = self.provider_model().to_string();
                if sent > 0 {
                    self.say(format!(
                        "{} of this conversation will be sent to {model} with your next \
                         message.",
                        plural(sent, "earlier image")
                    ));
                }
                if left_out > 0 {
                    self.say(format!(
                        "{} of this conversation will not be sent to {model}: it gets a \
                         note instead.",
                        plural(left_out, "earlier image")
                    ));
                }
            }
            ImagesEvent::Earlier { .. } => {}
            ImagesEvent::Loaded(image, protocol) => self.images.preview.loaded(image, &protocol),
            ImagesEvent::Encoded(response) => self.images.preview.encoded(&response),
        }
        Ok(())
    }

    async fn attached(&mut self, session: Uuid, here: bool, attached: Attached) -> Result<()> {
        let Attached {
            images,
            made,
            refused,
            visual,
            identical,
        } = attached;
        if here {
            self.say_refused(&refused);
            for image in &images {
                if let Some(notice) = &image.notice {
                    self.say(format!("{}: {notice}", image.reference.display()));
                }
            }
        }
        let Some(Visual { draft, request }) = visual else {
            self.images
                .pending
                .entry(session)
                .or_default()
                .extend(images);
            return Ok(());
        };

        let numbers: Vec<u32> = images.iter().map(|i| i.reference.number).collect();
        // `fix` asks for a change, so it runs in Code like `/code <text>`.
        let mode = match request.mode {
            VisualMode::Fix => ChatMode::Code,
            _ => self.session_mode(),
        };
        let mode = self.request_in(mode);
        let mut message = Outgoing {
            draft: draft.clone(),
            shown: draft,
            images,
            made,
            visual: Some(request.mode),
            ..Outgoing::text(request.prompt(&numbers), RunAuthority::Chat, mode)
        };
        // Those already attached stay so until the message goes.
        let unused = |message: &mut Outgoing| {
            let made = &message.made;
            message.images.retain(|i| made.contains(&i.reference.id));
        };
        if !refused.is_empty() || !here {
            unused(&mut message);
            self.give_back(session, message);
        } else if identical {
            let name = |i: usize| match request.images.get(i) {
                Some(word) => word.clone(),
                None => format!("#{}", numbers[i]),
            };
            self.show_user_message(&message.shown);
            self.say(visual::identical(&name(0), &name(1)));
            message.draft.clear();
            unused(&mut message);
            self.give_back(session, message);
        } else {
            if let Some(pending) = self.images.pending.get_mut(&session) {
                pending.retain(|i| !numbers.contains(&i.reference.number));
            }
            self.send(message).await?;
        }
        Ok(())
    }

    /// A message with images was refused: ask, or say why, and give it back.
    async fn refused(&mut self, session: Uuid, here: bool, refusal: &ImageRefusal) {
        self.runs.remove(&session);
        self.stop_queue(session);
        if self.processing_session == Some(session) {
            self.processing_session = None;
        }
        if here {
            self.is_processing = false;
            self.live_reply = None;
        }
        let Some(message) = self.unsent(session).await else {
            // It was stored, then a later call was refused.
            if here {
                self.show_error(refusal.to_string());
            }
            return;
        };
        if !here {
            self.give_back(session, message);
            self.error_message = Some(format!(
                "A message with images in another session was not sent. {refusal}"
            ));
            return;
        }
        if refusal.reason == Refused::UnknownVision {
            // What is typed when it appears was meant for something else.
            self.review_shown_at = Some(std::time::Instant::now());
            self.images.question = Some(Question {
                session,
                key: (*refusal.key).clone(),
                message,
            });
            return;
        }
        self.say(refusal_text(refusal, message.images.len()));
        self.give_back(session, message);
    }

    /// The question on screen, if it is.
    fn question(&self) -> Option<&Question> {
        self.images
            .question
            .as_ref()
            .filter(|q| self.mode == AppMode::Chat && self.session_id() == Some(q.session))
    }

    pub(super) fn asks_about_vision(&self) -> bool {
        self.question().is_some()
    }

    /// A key while the question is on screen.
    pub(super) async fn handle_question_key(&mut self, event: KeyEvent) -> Result<()> {
        if !(event.modifiers - KeyModifiers::SHIFT).is_empty() {
            return Ok(());
        }
        let answer = match event.code {
            KeyCode::Char('y' | 'Y') => Some(true),
            KeyCode::Char('n' | 'N') => Some(false),
            KeyCode::Esc => None,
            _ => return Ok(()),
        };
        if answer.is_some() && !self.review_ready {
            return Ok(());
        }
        let Some(Question {
            session,
            key,
            message,
        }) = self.images.question.take()
        else {
            return Ok(());
        };
        if let Some(reads_images) = answer {
            self.agent_service.answer_vision(key.clone(), reads_images);
        }
        match answer {
            Some(true) => return self.send(message).await,
            Some(false) => {
                let refusal = ImageRefusal {
                    reason: Refused::NoVision,
                    key: Box::new(key),
                };
                self.say(refusal_text(&refusal, message.images.len()));
            }
            None => self.notify("Nothing was sent"),
        }
        self.give_back(session, message);
        Ok(())
    }

    /// After a change of model, say what becomes of the images already in the
    /// conversation. Asks a local server about the model, so in the
    /// background.
    pub(super) fn announce_earlier_images(&self) {
        let Some(session) = self.session_id() else {
            return;
        };
        if self.messages.iter().all(|m| m.attachments.is_empty()) {
            return;
        }
        let service = self.agent_service.clone();
        let sender = self.event_sender();
        tokio::spawn(async move {
            match service.earlier_images(session).await {
                Ok((sent, left_out)) => {
                    let event = ImagesEvent::Earlier { sent, left_out };
                    let _ = sender.send(TuiEvent::Images(session, event));
                }
                Err(e) => tracing::debug!("Could not count the earlier images: {e}"),
            }
        });
    }

    /// `/visual-debug [mode] [images] [-- question]`.
    pub(super) async fn visual_command(&mut self, command: &str) -> Result<()> {
        let Some(session) = self.session_id() else {
            return Ok(());
        };
        if let Err(why) = self.start_visual(session, command).await? {
            if let Some(why) = why {
                self.say(format!("! {why}"));
            }
            self.give_back_draft(command);
        }
        Ok(())
    }

    /// Start a `/visual-debug`, or say why not. `Err(None)`: already said.
    async fn start_visual(
        &mut self,
        session: Uuid,
        command: &str,
    ) -> Result<std::result::Result<(), Option<String>>> {
        let request = match VisualRequest::parse(&command["/visual-debug".len()..]) {
            Ok(request) => request,
            Err(e) => return Ok(Err(Some(format!("{e}.")))),
        };
        if self.is_busy() {
            return Ok(Err(Some(
                "Wait for the current request to finish, or cancel it.".to_string(),
            )));
        }
        let mut sources = Vec::new();
        for word in &request.images {
            match self.image_source(session, word).await? {
                Ok(source) => sources.push(source),
                Err(why) => return Ok(Err(Some(format!("{why}.")))),
            }
        }
        if request.images.is_empty() {
            sources = match self.pending_images() {
                [] => self.last_images(session).await?,
                pending => pending.iter().cloned().map(Source::Pending).collect(),
            };
        }
        let why = if sources.is_empty() {
            "No image to look at. `/attach <file>` or `/paste` adds one.".to_string()
        } else if request.mode == VisualMode::Compare && sources.len() != 2 {
            "`compare` takes two images, the older first: `/visual-debug compare #1 new.png`."
                .to_string()
        } else if sources.len() > self.images_per_message() {
            format!("{}.", self.too_many())
        } else {
            let visual = Visual {
                draft: command.to_string(),
                request,
            };
            let started = self.start_attaching(sources, Some(visual)).await?;
            return Ok(if started { Ok(()) } else { Err(None) });
        };
        Ok(Err(Some(why)))
    }

    /// The images of the last message that had any.
    async fn last_images(&self, session: Uuid) -> Result<Vec<Source>> {
        let sent = self.message_service.images_for_session(session).await?;
        let last = sent
            .into_values()
            .max_by_key(|images| images.iter().map(|i| i.number).max());
        Ok(last
            .into_iter()
            .flatten()
            .filter(|image| !image.missing)
            .map(Source::Sent)
            .collect())
    }

    /// The attachments view: `/attach` alone.
    async fn open_images_view(&mut self) -> Result<()> {
        let Some(session) = self.session_id() else {
            return Ok(());
        };
        let mut sent: Vec<AttachmentRef> = self
            .message_service
            .images_for_session(session)
            .await?
            .into_values()
            .flatten()
            .collect();
        sent.sort_by_key(|image| image.number);
        let store = self.attachment_store.as_ref();
        let pending = self.pending_images().iter().map(|image| Row {
            reference: image.reference.clone(),
            size: Some(image.size_bytes),
            pending: true,
        });
        self.images.rows = pending
            .chain(sent.into_iter().map(|reference| Row {
                size: store.and_then(|store| store.size_of(session, &reference)),
                reference,
                pending: false,
            }))
            .collect();
        self.images.selected = 0;
        self.load_preview();
        self.switch_mode(AppMode::Attachments).await
    }

    pub(super) async fn handle_images_key(&mut self, event: KeyEvent) -> Result<()> {
        let last = self.images.rows.len().saturating_sub(1);
        let before = self.images.selected;
        if keys::is_cancel(&event) {
            self.images.preview.clear();
            return self.switch_mode(AppMode::Chat).await;
        } else if keys::is_up(&event) {
            self.images.selected = before.saturating_sub(1);
        } else if keys::is_down(&event) {
            self.images.selected = (before + 1).min(last);
        } else if keymap::REMOVE_IMAGE.pressed(&event) {
            let Some(row) = self.images.rows.get(before).filter(|row| row.pending) else {
                return Ok(());
            };
            let number = row.reference.number.to_string();
            self.detach_command(&number);
            self.images.rows.remove(before);
            self.images.selected = before.min(self.images.rows.len().saturating_sub(1));
            self.load_preview();
            return Ok(());
        }
        if self.images.selected != before {
            self.load_preview();
        }
        Ok(())
    }

    /// Decode the selected image in the background.
    fn load_preview(&mut self) {
        let selected = self.images.rows.get(self.images.selected);
        let (Some(row), Some(session), Some(store)) = (
            selected.filter(|row| row.size.is_some()),
            self.session_id(),
            self.attachment_store.clone(),
        ) else {
            self.images.preview.clear();
            return;
        };
        let sender = self.event_sender();
        self.images
            .preview
            .show(store, session, row.reference.clone(), sender);
    }

    pub(super) fn wants_image_preview(&self) -> bool {
        self.config.attachments.preview != ImagePreview::Off
    }

    /// Show previews with `picker`: how this terminal draws images.
    pub(super) fn set_image_picker(&mut self, picker: Picker) {
        self.images.preview.picker = Some(picker);
    }
}

fn references(images: &[PendingAttachment]) -> Vec<AttachmentRef> {
    images.iter().map(|image| image.reference.clone()).collect()
}

/// Why nothing was sent, and what to do about it.
fn refusal_text(refusal: &ImageRefusal, images: usize) -> String {
    let still = match images {
        1 => "Your message and 1 image are still here.".to_string(),
        n => format!("Your message and {n} images are still here."),
    };
    let advice = match refusal.reason {
        Refused::Private(_) => {
            "Choose a local vision model with /model, or permit remote images in your own \
             config: `[privacy] allow_images = true`"
        }
        Refused::NoVision | Refused::UnknownVision => {
            "Switch model with /model, or remove the image with /detach."
        }
        Refused::ImageTooLarge(_) => "Crop it to the part that matters, and attach that.",
        Refused::TooMany => "Remove some with /detach.",
        Refused::WindowTooSmall { .. } => {
            "Crop them to the part that matters, or use a larger context window."
        }
    };
    format!("! {refusal}\n{still}\n{advice}")
}

/// One image in the attachments view.
struct Row {
    reference: AttachmentRef,
    /// `None`: the file is missing.
    size: Option<u64>,
    pending: bool,
}

/// The image drawn in the attachments view. Decoding it, and encoding it for
/// the terminal, happen elsewhere.
#[derive(Default)]
struct Preview {
    /// `None`: `preview = "off"`.
    picker: Option<Picker>,
    wanted: Option<Uuid>,
    problem: Option<String>,
    /// Created with its worker for the first image.
    protocol: RefCell<Option<ThreadProtocol>>,
}

impl Preview {
    fn clear(&mut self) {
        self.wanted = None;
        self.problem = None;
        if let Some(protocol) = self.protocol.get_mut() {
            protocol.empty_protocol();
        }
    }

    fn show(
        &mut self,
        store: AttachmentStore,
        session: Uuid,
        image: AttachmentRef,
        sender: UnboundedSender<TuiEvent>,
    ) {
        self.clear();
        let Some(picker) = self.picker.clone() else {
            return;
        };
        self.wanted = Some(image.id);
        self.protocol
            .get_mut()
            .get_or_insert_with(|| ThreadProtocol::new(encoder(session, sender.clone()), None));
        tokio::task::spawn_blocking(move || {
            let loaded = store
                .read(session, &image)
                .map_err(|e| e.to_string())
                .and_then(|bytes| attachments::image::open(&bytes).map_err(|e| e.to_string()))
                .map(|picture| picker.new_resize_protocol(picture));
            let event = ImagesEvent::Loaded(image.id, Once::new(loaded));
            let _ = sender.send(TuiEvent::Images(session, event));
        });
    }

    fn loaded(
        &mut self,
        image: Uuid,
        loaded: &Once<std::result::Result<StatefulProtocol, String>>,
    ) {
        if self.wanted != Some(image) {
            return;
        }
        match (loaded.take(), self.protocol.get_mut()) {
            (Some(Ok(picture)), Some(protocol)) => protocol.replace_protocol(picture),
            (Some(Err(why)), _) => self.problem = Some(why),
            _ => {}
        }
    }

    fn encoded(&mut self, response: &Once<ResizeResponse>) {
        if let (Some(response), Some(protocol)) = (response.take(), self.protocol.get_mut()) {
            protocol.update_resized_protocol(response);
        }
    }

    fn render(&self, f: &mut Frame, area: Rect) {
        if area.width < MIN_PREVIEW.0 || area.height < MIN_PREVIEW.1 {
            return;
        }
        if let Some(why) = &self.problem {
            f.render_widget(Paragraph::new(format!("No preview: {why}")), area);
        } else if let (Some(_), Some(protocol)) = (self.wanted, self.protocol.borrow_mut().as_mut())
        {
            f.render_stateful_widget(StatefulImage::new(), area, protocol);
        }
    }
}

/// Start the thread that encodes images for the terminal. It ends with the
/// sender returned.
fn encoder(
    session: Uuid,
    events: UnboundedSender<TuiEvent>,
) -> std::sync::mpsc::Sender<ResizeRequest> {
    let (sender, requests) = std::sync::mpsc::channel::<ResizeRequest>();
    let spawned = std::thread::Builder::new()
        .name("crustly-preview".to_string())
        .spawn(move || {
            for request in requests {
                match request.resize_encode() {
                    Ok(response) => {
                        let event = ImagesEvent::Encoded(Once::new(response));
                        if events.send(TuiEvent::Images(session, event)).is_err() {
                            return;
                        }
                    }
                    Err(e) => tracing::debug!("Could not encode a preview: {e}"),
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("Failed to start the preview thread: {e}");
    }
    sender
}

/// The images that go with the next message, for the line above the input.
fn pending_line(app: &App) -> Option<Line<'static>> {
    let t = &app.theme;
    let mut spans: Vec<Span> = app
        .pending_images()
        .iter()
        .map(|image| {
            let shown = format!(" {}  ", image.reference.display());
            Span::styled(shown, t.fg(t.accent_soft))
        })
        .collect();
    if app.attaching() {
        spans.push(Span::styled(" attaching…", t.muted()));
    }
    (!spans.is_empty()).then(|| Line::from(spans))
}

/// The question about the model, in place of the input.
fn question_text(t: &Theme, question: &Question) -> Vec<Line<'static>> {
    let Question { key, .. } = question;
    let mut ask = "Can this model process images?".to_string();
    if key.name_suggests_vision() {
        ask.push_str(" Its name suggests that it can.");
    }
    vec![
        Line::styled(ask, t.bold(t.text)),
        Line::styled(
            format!("{} · {} ({})", key.model, key.provider, key.endpoint),
            t.text(),
        ),
        Line::default(),
        Line::styled(format!("To stop being asked: {}", key.setting()), t.muted()),
    ]
}

/// Its keys, dim until letters answer.
fn question_keys(app: &App) -> Line<'static> {
    let t = &app.theme;
    let armed = app.review_armed();
    let keys = [
        ("y", "yes, for this session", armed),
        ("n", "no", armed),
        ("Esc", "do not send", true),
    ];
    let spans = keys.into_iter().flat_map(|(key, what, live)| {
        let styles = match live {
            true => (t.bold(t.accent), t.text()),
            false => (t.muted(), t.muted()),
        };
        [
            Span::styled(key, styles.0),
            Span::styled(format!(" {what}   "), styles.1),
        ]
    });
    Line::from(spans.collect::<Vec<_>>())
}

fn wrapped(lines: Vec<Line<'static>>) -> Paragraph<'static> {
    Paragraph::new(lines).wrap(Wrap { trim: false })
}

fn rows_of(lines: Vec<Line<'static>>, width: u16) -> u16 {
    u16::try_from(wrapped(lines).line_count(width)).unwrap_or(u16::MAX)
}

/// Rows of images above the input, at most.
const MAX_IMAGE_ROWS: u16 = 4;

/// Rows that images, or the question about them, add to an input of `height`.
pub(super) fn input_height(app: &App, width: u16, height: u16) -> u16 {
    if let Some(question) = app.question() {
        let inside = width.saturating_sub(4);
        let text = rows_of(question_text(&app.theme, question), inside);
        return text + 1 + rows_of(vec![question_keys(app)], inside) + 2;
    }
    pending_line(app).map_or(height, |line| {
        height + rows_of(vec![line], width).clamp(1, MAX_IMAGE_ROWS)
    })
}

/// Draw what goes above the input, or in its place. Returns what is left for
/// the input, `None` for nothing.
pub(super) fn render_above_input(f: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let t = &app.theme;
    if let Some(question) = app.question() {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(t.fg(t.warning))
            .padding(ratatui::widgets::Padding::horizontal(1))
            .title(" Vision capability is unknown ");
        let inner = block.inner(area);
        f.render_widget(block, area);
        // The keys keep their rows, whatever is left for the text.
        let keys = question_keys(app);
        let rows = rows_of(vec![keys.clone()], inner.width);
        let [text, foot] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(rows)]).areas(inner);
        f.render_widget(wrapped(question_text(t, question)), text);
        f.render_widget(wrapped(vec![keys]), foot);
        return None;
    }
    let Some(line) = pending_line(app) else {
        return Some(area);
    };
    // The input comes first: a row of text and its borders.
    let rows = rows_of(vec![line.clone()], area.width)
        .clamp(1, MAX_IMAGE_ROWS)
        .min(area.height.saturating_sub(3));
    let [above, input] =
        Layout::vertical([Constraint::Length(rows), Constraint::Min(0)]).areas(area);
    f.render_widget(wrapped(vec![line]), above);
    Some(input)
}

/// The images of a message, under its text in the transcript.
pub(super) fn message_lines(t: &Theme, images: &[AttachmentRef]) -> Vec<Line<'static>> {
    let style = |missing| match missing {
        true => t.muted(),
        false => t.fg(t.accent_soft),
    };
    images
        .iter()
        .map(|image| Line::styled(image.display(), style(image.missing)))
        .collect()
}

/// `1.4 MB`, `312 KB`.
fn size_text(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        format!("{:.0} KB", kb.ceil())
    } else {
        format!("{:.1} MB", kb / 1024.0)
    }
}

/// Where the selection is, for the title.
pub(super) fn place(app: &App) -> String {
    match app.images.rows.len() {
        0 => String::new(),
        count => format!("{}/{count}", app.images.selected + 1),
    }
}

/// The attachments view.
pub(super) fn render_view(f: &mut Frame, app: &App, area: Rect) {
    let images = &app.images;
    let t = &app.theme;
    let Some(selected) = images.rows.get(images.selected) else {
        let text = "No image in this session. /attach <file> adds one, /paste takes the one in \
                    the clipboard, and @ picks a file.";
        f.render_widget(wrapped(vec![Line::styled(text, t.muted())]), area);
        return;
    };

    let list_width = (area.width / 3).max(24).min(area.width);
    let [list, right] =
        Layout::horizontal([Constraint::Length(list_width), Constraint::Min(0)]).areas(area);
    let rows = list.height as usize;
    let first = (images.selected + 1).saturating_sub(rows);
    let lines: Vec<Line> = images
        .rows
        .iter()
        .enumerate()
        .skip(first)
        .take(rows)
        .map(|(i, row)| {
            let style = if i == images.selected {
                t.bold(t.text).bg(t.selection)
            } else if row.pending {
                t.fg(t.accent_soft)
            } else {
                t.muted()
            };
            let mark = if i == images.selected { "▌ " } else { "  " };
            Line::styled(format!("{mark}{}", row.reference.display()), style)
        })
        .collect();
    f.render_widget(Paragraph::new(lines), list);

    let image = &selected.reference;
    let details = vec![
        Line::styled(format!("#{} {}", image.number, image.name), t.bold(t.text)),
        Line::from(format!(
            "{}×{} px, {}, {}",
            image.width,
            image.height,
            image.media_type,
            selected
                .size
                .map_or_else(|| "file missing".to_string(), size_text)
        )),
        Line::styled(
            if selected.pending {
                "goes with your next message"
            } else {
                "sent"
            },
            t.muted(),
        ),
    ];
    let [preview, _, below] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(details.len() as u16),
    ])
    .areas(right);
    f.render_widget(Paragraph::new(details), below);
    images.preview.render(f, preview);
}

#[cfg(test)]
mod tests;

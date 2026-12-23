//! Which images a model gets, and what stands in for the others (ADR 0013).
//!
//! The conversation holds references to stored images. Before every model
//! call [`plan_images`] decides, from facts gathered beforehand, which are
//! sent; [`resolve_images`] then puts their bytes into the request, never into
//! the context.
//!
//! Two rules come before everything else. Images go to a remote provider only
//! with `[privacy] allow_images = true`, and only to a model known to read
//! them or that the user has confirmed. An image of the message being answered
//! that may not be sent refuses the request; one of an earlier message is
//! replaced by a note.

use crate::attachments::{AttachmentRef, AttachmentStore};
use crate::llm::provider::capability::{Cap, Fingerprint};
use crate::llm::provider::vision::{has_cloud_tag, Relay};
use crate::llm::provider::{model_hints, ContentBlock, ImageSource, LLMRequest, Message, Provider};
use base64::Engine as _;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use uuid::Uuid;

/// Most images in one request, whatever the provider.
pub const MAX_IMAGES_PER_REQUEST: usize = 20;

/// Side of the square patches a model reads an image in, for the estimate.
const PATCH: u32 = 28;

/// What a provider documents that it accepts.
struct Limits {
    /// All images of a request, in Base64.
    request_bytes: Option<u64>,
    /// One image, in patches of 32 px.
    patches: Option<u64>,
}

const MB: u64 = 1024 * 1024;

/// Limits by provider name, read in December 2026. Those per image that every
/// stored image already respects (Anthropic: 10 MB in Base64, 8000 px) are not
/// repeated here.
const LIMITS: &[(&str, Limits)] = &[
    (
        "anthropic",
        Limits {
            request_bytes: Some(128 * MB),
            patches: None,
        },
    ),
    (
        "gemini",
        Limits {
            request_bytes: Some(20 * MB),
            patches: None,
        },
    ),
    (
        "openai",
        Limits {
            request_bytes: Some(512 * MB),
            patches: Some(30_000),
        },
    ),
    (
        "azure-openai",
        Limits {
            request_bytes: Some(512 * MB),
            patches: Some(30_000),
        },
    ),
];

const NO_LIMITS: Limits = Limits {
    request_bytes: None,
    patches: None,
};

fn limits_of(provider: &str) -> &'static Limits {
    LIMITS
        .iter()
        .find(|(name, _)| *name == provider)
        .map_or(&NO_LIMITS, |(_, limits)| limits)
}

impl Limits {
    /// Whether one image is within what the provider reads.
    fn accepts(&self, image: &AttachmentRef) -> bool {
        let patches = u64::from(image.width.div_ceil(32)) * u64::from(image.height.div_ceil(32));
        self.patches.is_none_or(|most| patches <= most)
    }
}

/// Size of `bytes` once in Base64.
fn encoded_size(bytes: u64) -> u64 {
    bytes.div_ceil(3) * 4
}

/// Where an image sent to a model ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// This machine or the user's network.
    Local,
    Remote(Remote),
}

/// Why a destination counts as remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remote {
    /// The provider itself.
    Provider,
    /// A local server that forwards this model's requests.
    Relayed,
    /// A local server that could not say whether it forwards them.
    Unchecked,
}

/// Where images sent to `model` go. In doubt, remote.
pub fn image_destination(provider: &dyn Provider, model: &str) -> Destination {
    if !provider.is_local() {
        return Destination::Remote(Remote::Provider);
    }
    // Ollama can also sit behind an OpenAI-compatible endpoint, so its tag
    // counts on every local server.
    match provider.relay(model) {
        _ if has_cloud_tag(model) => Destination::Remote(Remote::Relayed),
        Relay::Yes => Destination::Remote(Remote::Relayed),
        Relay::Unknown => Destination::Remote(Remote::Unchecked),
        Relay::No => Destination::Local,
    }
}

/// What the user's answer about a model covers: change any part and the
/// question is open again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisionKey {
    pub session: Uuid,
    pub provider: String,
    pub endpoint: String,
    pub model: String,
    /// What the server had loaded, when it says so.
    pub fingerprint: Option<Fingerprint>,
}

impl VisionKey {
    pub fn new(session: Uuid, provider: &dyn Provider, model: &str) -> Self {
        Self {
            session,
            provider: provider.name().to_string(),
            endpoint: provider.endpoint(),
            model: model.to_string(),
            fingerprint: provider.fingerprint(model),
        }
    }

    /// Whether the model's name suggests that it reads images. Only a hint,
    /// shown with the question.
    pub fn name_suggests_vision(&self) -> bool {
        model_hints::is_vision_model(&self.model)
    }

    /// The configuration that answers the question for good.
    pub fn setting(&self) -> String {
        let section = match self.provider.as_str() {
            "azure-openai" => "azure".to_string(),
            name @ ("anthropic" | "openai" | "gemini" | "qwen" | "ollama") => name.to_string(),
            name => format!("openai_compatible.{name}"),
        };
        format!("[providers.{section}] vision = true")
    }
}

/// The user's answers, yes and no alike, for as long as Crustly runs. Never
/// written anywhere.
#[derive(Debug, Default)]
pub struct VisionAnswers(Mutex<Vec<(VisionKey, bool)>>);

impl VisionAnswers {
    pub fn record(&self, key: VisionKey, reads_images: bool) {
        let mut answers = self.0.lock().unwrap_or_else(|e| e.into_inner());
        answers.retain(|(known, _)| *known != key);
        answers.push((key, reads_images));
    }

    pub fn get(&self, key: &VisionKey) -> Option<bool> {
        let answers = self.0.lock().unwrap_or_else(|e| e.into_inner());
        answers
            .iter()
            .find(|(known, _)| known == key)
            .map(|(_, answer)| *answer)
    }
}

/// The model a request is for, and what is known about sending it images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTarget {
    pub key: VisionKey,
    pub destination: Destination,
    /// `[privacy] allow_images`.
    pub allow_images: bool,
    pub vision: Cap,
    /// The user's answer for this model in this session.
    pub answer: Option<bool>,
    /// The provider takes over from another one that failed.
    pub fallback: bool,
}

impl ImageTarget {
    /// Whether images may go to this provider at all.
    ///
    /// A provider that takes over needs the setting even when it is local:
    /// the user saw their image go to another one.
    pub fn permitted(&self) -> bool {
        self.allow_images || (!self.fallback && self.destination == Destination::Local)
    }

    /// Whether the model reads images. The user's answer only fills in for
    /// "unknown", and nobody is asked in the middle of a run.
    fn reads_images(&self) -> Option<bool> {
        match self.vision.value() {
            None if self.fallback => Some(false),
            None => self.answer,
            known => known,
        }
    }

    /// Whether images would be sent, limits aside.
    pub fn accepts_images(&self) -> bool {
        self.permitted() && self.reads_images() == Some(true)
    }

    fn refusal(&self) -> Option<Refused> {
        if !self.permitted() {
            return Some(Refused::Private(self.destination));
        }
        match self.reads_images() {
            Some(true) => None,
            Some(false) => Some(Refused::NoVision),
            None => Some(Refused::UnknownVision),
        }
    }
}

/// An image of the conversation, as [`plan_images`] sees it.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    pub image: &'a AttachmentRef,
    /// Size of the stored file, `None` when it is missing.
    pub bytes: Option<u64>,
    /// Belongs to the message being answered.
    pub current: bool,
    /// Left out to free context.
    pub dropped: bool,
}

/// Why the images of a message are not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// They would leave the machine, and `allow_images` is off.
    Private(Destination),
    NoVision,
    /// Nobody knows whether the model reads images: ask.
    UnknownVision,
    /// The provider does not take an image this large (its number).
    ImageTooLarge(u32),
    /// More images, or more data, than the provider takes at once.
    TooMany,
    /// The images alone take more than the context window has left.
    WindowTooSmall {
        tokens: u32,
        window: u32,
    },
}

/// Decide which images go into a request: those of the current message, all
/// or none, then earlier ones from the newest back while they fit. The rest
/// are replaced by notes.
///
/// `candidates` are in conversation order. Returns the images to replace.
pub fn plan_images(
    candidates: &[Candidate<'_>],
    target: &ImageTarget,
) -> Result<HashSet<Uuid>, Refused> {
    let limits = limits_of(&target.key.provider);
    let mut unsent: HashSet<Uuid> = candidates.iter().map(|c| c.image.id).collect();
    let (current, earlier): (Vec<_>, Vec<_>) = candidates
        .iter()
        .filter_map(|c| c.bytes.map(|bytes| (c, encoded_size(bytes))))
        .partition(|(c, _)| c.current);

    if !current.is_empty() {
        if let Some(refused) = target.refusal() {
            return Err(refused);
        }
    }

    let mut count = 0;
    let mut total = 0;
    let mut fits = |bytes: u64| {
        let ok = count < MAX_IMAGES_PER_REQUEST
            && limits
                .request_bytes
                .is_none_or(|most| total + bytes <= most);
        if ok {
            count += 1;
            total += bytes;
        }
        ok
    };
    for (candidate, bytes) in current {
        if !limits.accepts(candidate.image) {
            return Err(Refused::ImageTooLarge(candidate.image.number));
        }
        if !fits(bytes) {
            return Err(Refused::TooMany);
        }
        unsent.remove(&candidate.image.id);
    }
    if target.refusal().is_none() {
        for (candidate, bytes) in earlier.into_iter().rev() {
            if candidate.dropped || !limits.accepts(candidate.image) {
                continue;
            }
            // The oldest go first, not the largest.
            if !fits(bytes) {
                break;
            }
            unsent.remove(&candidate.image.id);
        }
    }
    Ok(unsent)
}

/// A message that was not sent because of its images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRefusal {
    pub reason: Refused,
    /// The model it was for. Its key is what an answer is recorded under.
    pub key: Box<VisionKey>,
}

impl std::fmt::Display for ImageRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let VisionKey {
            provider, model, ..
        } = &*self.key;
        match self.reason {
            Refused::Private(Destination::Remote(Remote::Relayed)) => write!(
                f,
                "{provider} forwards {model} to a remote server, and images are kept local."
            ),
            Refused::Private(Destination::Remote(Remote::Unchecked)) => write!(
                f,
                "{provider} did not say whether it runs {model} itself or forwards it to a \
                 remote server, and images are kept local."
            ),
            Refused::Private(_) => write!(
                f,
                "{provider} is a remote provider, and images are kept local."
            ),
            Refused::NoVision => write!(f, "{model} does not read images."),
            Refused::UnknownVision => {
                write!(f, "It is not known whether {model} reads images.")
            }
            Refused::ImageTooLarge(number) => {
                write!(f, "Image #{number} is larger than {provider} accepts.")
            }
            Refused::TooMany => write!(
                f,
                "The images of this message are more than {provider} accepts at once."
            ),
            Refused::WindowTooSmall { tokens, window } => write!(
                f,
                "The images of this message need about {tokens} tokens and do not fit \
                 {model}'s {window}-token context window with the rest of the request."
            ),
        }?;
        write!(f, " Nothing was sent.")
    }
}

/// What stands in for an image that is not sent.
pub fn note(image: &AttachmentRef) -> String {
    format!(
        "[Image #{} \"{}\", {}×{}: not included in this request. You cannot see it. Ask the \
         user to attach it again if you need it.]",
        image.number, image.name, image.width, image.height
    )
}

/// How much of the window an image takes with one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageCost {
    /// The `image_tokens` key: the same for every image.
    fixed: Option<u32>,
    /// The most the provider counts, however large the image.
    cap: Option<u32>,
}

impl ImageCost {
    pub fn of(provider: &dyn Provider, model: &str) -> Self {
        Self {
            fixed: provider.image_tokens(model),
            cap: (provider.name() == "anthropic").then(|| anthropic_cap(model)),
        }
    }

    /// Estimated tokens of an image. Cautious without a cap: most providers
    /// shrink large images themselves.
    pub fn tokens(&self, image: &AttachmentRef) -> u32 {
        if let Some(fixed) = self.fixed {
            return fixed;
        }
        let patches = image.width.div_ceil(PATCH) * image.height.div_ceil(PATCH);
        self.cap.map_or(patches, |cap| patches.min(cap))
    }
}

/// Claude models shrink an image to 1,568 tokens, or to 4,784 since Opus 4.7.
/// A model not known here gets the larger figure.
fn anthropic_cap(model: &str) -> u32 {
    const SMALLER: &[&str] = &[
        "claude-3",
        "claude-opus-4-0",
        "claude-opus-4-1",
        "claude-opus-4-2025",
        "claude-opus-4-5",
        "claude-opus-4-6",
        "claude-sonnet-4",
        "claude-haiku-4",
    ];
    if SMALLER.iter().any(|m| model.starts_with(m)) {
        1_568
    } else {
        4_784
    }
}

/// The images of a conversation that need special treatment.
#[derive(Debug, Clone, Default)]
pub struct ContextImages {
    /// Images of the message being answered, for all its tool rounds.
    pub current: HashSet<Uuid>,
    /// Earlier images left out to free context.
    pub dropped: HashSet<Uuid>,
    /// Images the last plan replaced by notes.
    pub unsent: HashSet<Uuid>,
    pub cost: ImageCost,
}

impl ContextImages {
    /// Whether a note stands in for the image.
    pub fn is_note(&self, image: &AttachmentRef) -> bool {
        self.dropped.contains(&image.id) || self.unsent.contains(&image.id)
    }
}

/// The stored images `messages` refer to, in order.
pub fn references(messages: &[Message]) -> impl Iterator<Item = &AttachmentRef> {
    messages
        .iter()
        .flat_map(|m| &m.content)
        .filter_map(|block| match block {
            ContentBlock::Image {
                source: ImageSource::Attachment(image),
            } => Some(image),
            _ => None,
        })
}

/// Replace by their notes the images that are not sent.
pub(crate) fn write_notes(messages: &mut [Message], images: &ContextImages) {
    for block in messages.iter_mut().flat_map(|m| &mut m.content) {
        if let ContentBlock::Image {
            source: ImageSource::Attachment(image),
        } = block
        {
            if images.is_note(image) {
                let text = note(image);
                *block = ContentBlock::Text { text };
            }
        }
    }
}

/// Load the images `request` still refers to, each behind its label. One that
/// can no longer be read becomes a note.
///
/// Called last, after the request has been observed and logged.
pub async fn resolve_images(
    request: &mut LLMRequest,
    store: Option<&AttachmentStore>,
    session: Uuid,
) {
    let wanted: Vec<AttachmentRef> = references(&request.messages).cloned().collect();
    if wanted.is_empty() {
        return;
    }
    let mut loaded = match store.cloned() {
        Some(store) => tokio::task::spawn_blocking(move || load(&store, session, &wanted))
            .await
            .unwrap_or_default(),
        None => HashMap::new(),
    };
    for message in &mut request.messages {
        if references(std::slice::from_ref(message)).next().is_none() {
            continue;
        }
        let blocks = std::mem::take(&mut message.content);
        for block in blocks {
            let ContentBlock::Image {
                source: ImageSource::Attachment(image),
            } = block
            else {
                message.content.push(block);
                continue;
            };
            let Some(data) = loaded.remove(&image.id) else {
                message
                    .content
                    .push(ContentBlock::Text { text: note(&image) });
                continue;
            };
            message.content.push(ContentBlock::Text {
                text: image.label(),
            });
            message.content.push(ContentBlock::Image {
                source: ImageSource::Base64 {
                    media_type: image.media_type,
                    data,
                },
            });
        }
    }
}

fn load(store: &AttachmentStore, session: Uuid, images: &[AttachmentRef]) -> HashMap<Uuid, String> {
    images
        .iter()
        .filter_map(|image| match store.read(session, image) {
            Ok(bytes) => {
                let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                Some((image.id, data))
            }
            Err(e) => {
                tracing::warn!("Attachment {} could not be read: {}", image.id, e.kind());
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;

//! `content` of a Chat Completions request message: a string, or a list of
//! parts when the message holds images. Replies always carry a string, and
//! keep a type of their own.

use super::error::Result;
use super::types::{unresolved_image, ImageSource};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub(super) enum MessageContent {
    Text(String),
    Parts(Vec<ContentPart>),
}

impl From<String> for MessageContent {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

#[cfg(test)]
impl MessageContent {
    /// The text of a message without images.
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Parts(_) => panic!("expected a string, got a list of parts"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum ContentPart {
    Text { text: String },
    ImageUrl { image_url: ImageUrl },
}

#[derive(Clone, PartialEq, Serialize)]
pub(super) struct ImageUrl {
    url: String,
}

/// By hand: an image must never end up in a log.
impl std::fmt::Debug for ImageUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageUrl({} characters)", self.url.len())
    }
}

/// Collects a message's text and images in order.
#[derive(Default)]
pub(super) struct MessageParts {
    parts: Vec<ContentPart>,
    has_images: bool,
}

impl MessageParts {
    pub fn text(&mut self, text: &str) {
        self.parts.push(ContentPart::Text {
            text: text.to_string(),
        });
    }

    /// `detail` is left out: servers other than OpenAI may refuse it.
    pub fn image(&mut self, source: ImageSource) -> Result<()> {
        let ImageSource::Base64 { media_type, data } = source else {
            return Err(unresolved_image());
        };
        self.has_images = true;
        self.parts.push(ContentPart::ImageUrl {
            image_url: ImageUrl {
                url: format!("data:{media_type};base64,{data}"),
            },
        });
        Ok(())
    }

    /// The list, or `None` without images: the message is then a string, the
    /// only form some servers accept.
    pub fn into_content(self) -> Option<MessageContent> {
        self.has_images.then_some(MessageContent::Parts(self.parts))
    }
}

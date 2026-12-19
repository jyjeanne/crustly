//! Incremental Server-Sent Events decoder.
//!
//! Network chunks never line up with events: one chunk can hold several
//! events, one event can span several chunks, and a multi-byte UTF-8
//! character can be split between two chunks. [`SseDecoder`] keeps the bytes
//! of an unfinished line across calls and returns whole events only.
//!
//! Rules (the subset of the WHATWG event-stream format OpenAI-compatible
//! servers use): lines end with LF or CRLF; `data:` lines (with or without
//! the space after the colon) accumulate, joined by `\n`, until a blank line
//! dispatches the event; lines starting with `:` are comments (keep-alives),
//! reported as [`SseItem::Comment`] so a caller can count them as activity;
//! `event:`, `id:`, `retry:` and unknown fields are ignored.

/// One decoded item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SseItem {
    /// The data of a complete event (`data:` lines joined by `\n`).
    Data(String),
    /// A comment line (`: keep-alive`): activity, no event.
    Comment,
    /// The stream is not valid UTF-8 (strict decoders only).
    InvalidUtf8,
}

/// Decodes an event stream incrementally.
#[derive(Debug, Default)]
pub struct SseDecoder {
    /// Bytes of a line not yet terminated by `\n`.
    pending: Vec<u8>,
    /// `data:` lines of the event being read.
    data: Option<String>,
    /// Report invalid UTF-8 instead of replacing it with U+FFFD.
    strict_utf8: bool,
    /// Set once invalid UTF-8 was reported: nothing more is decoded.
    failed: bool,
}

impl SseDecoder {
    /// A decoder that replaces invalid UTF-8 (the historical behaviour).
    pub fn lossy() -> Self {
        Self::default()
    }

    /// A decoder that reports invalid UTF-8 as [`SseItem::InvalidUtf8`].
    pub fn strict() -> Self {
        Self {
            strict_utf8: true,
            ..Self::default()
        }
    }

    /// Items completed by `bytes`.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<SseItem> {
        let mut items = Vec::new();
        if self.failed {
            return items;
        }
        self.pending.extend_from_slice(bytes);
        let mut start = 0;
        while let Some(offset) = self.pending[start..].iter().position(|&b| b == b'\n') {
            let end = start + offset;
            // `\n` never occurs inside a multi-byte character, so a complete
            // line is always a whole number of characters.
            let line = self.pending[start..end].to_vec();
            start = end + 1;
            if !self.on_line(&line, &mut items) {
                break;
            }
        }
        self.pending.drain(..start.min(self.pending.len()));
        items
    }

    /// Items left at the end of the stream: a last line without a newline,
    /// and an event the server did not close with a blank line.
    pub fn finish(&mut self) -> Vec<SseItem> {
        let mut items = Vec::new();
        if self.failed {
            return items;
        }
        if !self.pending.is_empty() {
            let line = std::mem::take(&mut self.pending);
            if !self.on_line(&line, &mut items) {
                return items;
            }
        }
        if let Some(data) = self.data.take() {
            items.push(SseItem::Data(data));
        }
        items
    }

    /// Handle one line (without its `\n`); `false` once decoding failed.
    fn on_line(&mut self, raw: &[u8], items: &mut Vec<SseItem>) -> bool {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let line = match std::str::from_utf8(raw) {
            Ok(line) => std::borrow::Cow::Borrowed(line),
            Err(_) if self.strict_utf8 => {
                self.failed = true;
                self.pending.clear();
                items.push(SseItem::InvalidUtf8);
                return false;
            }
            Err(_) => String::from_utf8_lossy(raw),
        };

        if line.is_empty() {
            if let Some(data) = self.data.take() {
                items.push(SseItem::Data(data));
            }
            return true;
        }
        if line.starts_with(':') {
            items.push(SseItem::Comment);
            return true;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line.as_ref(), ""),
        };
        if field == "data" {
            match &mut self.data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(value);
                }
                None => self.data = Some(value.to_string()),
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(s: &str) -> SseItem {
        SseItem::Data(s.to_string())
    }

    fn all(decoder: &mut SseDecoder, chunks: &[&[u8]]) -> Vec<SseItem> {
        let mut items = Vec::new();
        for chunk in chunks {
            items.extend(decoder.feed(chunk));
        }
        items.extend(decoder.finish());
        items
    }

    #[test]
    fn single_event() {
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(&mut d, &[b"data: {\"a\":1}\n\n"]),
            vec![data("{\"a\":1}")]
        );
    }

    #[test]
    fn several_events_in_one_chunk() {
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(&mut d, &[b"data: 1\n\ndata: 2\n\ndata: [DONE]\n\n"]),
            vec![data("1"), data("2"), data("[DONE]")]
        );
    }

    #[test]
    fn one_event_split_across_chunks() {
        let mut d = SseDecoder::strict();
        assert_eq!(d.feed(b"da"), vec![]);
        assert_eq!(d.feed(b"ta: hel"), vec![]);
        assert_eq!(d.feed(b"lo\n"), vec![]);
        assert_eq!(d.feed(b"\n"), vec![data("hello")]);
    }

    #[test]
    fn multibyte_utf8_split_across_chunks() {
        let bytes = "data: héllo 🦀\n\n".as_bytes();
        // Split inside the 2-byte é and inside the 4-byte crab.
        let e = bytes.iter().position(|&b| b == 0xC3).unwrap() + 1;
        let crab = bytes.iter().position(|&b| b == 0xF0).unwrap() + 2;
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(&mut d, &[&bytes[..e], &bytes[e..crab], &bytes[crab..]]),
            vec![data("héllo 🦀")]
        );
    }

    #[test]
    fn crlf_and_lf_line_endings() {
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(&mut d, &[b"data: a\r\n\r\ndata: b\n\n"]),
            vec![data("a"), data("b")]
        );
    }

    #[test]
    fn multiple_data_lines_are_joined() {
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(&mut d, &[b"data: {\"a\":\ndata: 1}\n\n"]),
            vec![data("{\"a\":\n1}")]
        );
    }

    #[test]
    fn data_without_a_space_after_the_colon() {
        let mut d = SseDecoder::strict();
        assert_eq!(all(&mut d, &[b"data:x\n\n"]), vec![data("x")]);
    }

    #[test]
    fn comments_and_other_fields_produce_no_event() {
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(
                &mut d,
                &[
                    b": keep-alive\n\n",
                    b"event: message\nid: 7\nretry: 10\ndata: x\n\n"
                ]
            ),
            vec![SseItem::Comment, data("x")]
        );
    }

    #[test]
    fn last_event_without_blank_line_is_flushed_at_eof() {
        let mut d = SseDecoder::strict();
        assert_eq!(all(&mut d, &[b"data: tail"]), vec![data("tail")]);
    }

    #[test]
    fn empty_stream_has_no_items() {
        let mut d = SseDecoder::strict();
        assert_eq!(all(&mut d, &[]), vec![]);
    }

    #[test]
    fn invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy() {
        let bad: &[u8] = b"data: \xFF\xFE\n\ndata: next\n\n";
        let mut strict = SseDecoder::strict();
        assert_eq!(all(&mut strict, &[bad]), vec![SseItem::InvalidUtf8]);

        let mut lossy = SseDecoder::lossy();
        let items = all(&mut lossy, &[bad]);
        assert_eq!(items.len(), 2);
        assert_eq!(items[1], data("next"));
    }

    #[test]
    fn truncated_multibyte_character_at_eof_is_an_error_when_strict() {
        let mut d = SseDecoder::strict();
        assert_eq!(
            all(&mut d, &[b"data: \xE2\x82"]),
            vec![SseItem::InvalidUtf8]
        );
    }
}

//! The chat transcript: what a reply is made of, its rendered lines, and
//! which part of it is on screen (docs/tui-redesign.md §5.2).

use super::app::{App, DisplayMessage};
use crate::llm::agent::AgentEvent;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

/// How far Page Up and Page Down move, in rows.
const PAGE: usize = 10;

/// A part of a reply, in the order it was produced.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TranscriptBlock {
    /// What the model wrote in one go, between two of its tool calls.
    Text(String),
}

impl TranscriptBlock {
    fn is_blank(&self) -> bool {
        let Self::Text(text) = self;
        text.trim().is_empty()
    }
}

/// The reply being produced.
#[derive(Debug, Clone)]
pub struct LiveReply {
    /// Its place in the transcript, which the finished message keeps.
    pub id: Uuid,
    pub blocks: Vec<TranscriptBlock>,
    /// Whether the last block belongs to the model call in progress.
    open: bool,
}

impl Default for LiveReply {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            blocks: Vec::new(),
            open: false,
        }
    }
}

impl LiveReply {
    /// Whether there is nothing to show yet.
    pub fn is_blank(&self) -> bool {
        self.blocks.iter().all(TranscriptBlock::is_blank)
    }

    pub fn push(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::NextReply => self.open = false,
            AgentEvent::Text(text) => match self.blocks.last_mut() {
                Some(TranscriptBlock::Text(last)) if self.open => last.push_str(&text),
                _ => {
                    self.blocks.push(TranscriptBlock::Text(text));
                    self.open = true;
                }
            },
        }
    }

    /// The blocks before the final text, and that text. `text` is the answer
    /// as the agent reports it: it takes the place of the block it was
    /// streamed as. Everything else that was on screen stays.
    pub fn finish(mut self, text: String) -> (Vec<TranscriptBlock>, String) {
        let streamed = match self.blocks.last() {
            Some(TranscriptBlock::Text(last)) => {
                self.open || (!last.trim().is_empty() && text.starts_with(last.trim_end()))
            }
            None => false,
        };
        let mut content = text;
        if streamed || content.trim().is_empty() {
            if let Some(TranscriptBlock::Text(last)) = self.blocks.pop() {
                if content.trim().is_empty() {
                    content = last;
                }
            }
        }
        self.blocks.retain(|block| !block.is_blank());
        (self.blocks, content)
    }
}

/// Which part of the transcript is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollState {
    /// The newest output.
    #[default]
    Follow,
    /// This place stays at the top of the view, whatever comes after it.
    Anchored {
        entry: Uuid,
        /// The line before wrapping, counted from the first line of the
        /// entry's text: what is above it (the thinking block) can change.
        line: isize,
        /// The wrapped row inside that line.
        row: usize,
    },
}

/// An entry's lines, and the rows each takes once wrapped.
#[derive(Debug)]
pub(super) struct Rendered {
    lines: Vec<Line<'static>>,
    /// Lines above the text: the title, the thinking block.
    head: usize,
    rows: Vec<usize>,
    width: u16,
}

impl Rendered {
    pub fn new(lines: Vec<Line<'static>>, head: usize, width: u16) -> Arc<Self> {
        let rows = lines
            .iter()
            .map(|line| {
                Paragraph::new(line.clone())
                    .wrap(Wrap { trim: false })
                    .line_count(width.max(1))
                    .max(1)
            })
            .collect();
        Arc::new(Self {
            lines,
            head,
            rows,
            width,
        })
    }

    fn height(&self) -> usize {
        self.rows.iter().sum()
    }
}

/// Each message's rendered lines, keyed by message id and checked against
/// what they were rendered from. Parsing markdown and highlighting code for
/// the whole transcript on every frame - ten a second while anything
/// animates - made long sessions sluggish; now a message is rendered once,
/// and again only if it or the width changes.
#[derive(Default)]
pub struct MessageLineCache {
    entries: RefCell<HashMap<Uuid, (u64, Arc<Rendered>)>>,
}

impl MessageLineCache {
    /// The message's lines: from the cache when it holds them for `key` and
    /// `width`, else from `render`, which also says how many are its head.
    pub(super) fn get(
        &self,
        id: Uuid,
        key: u64,
        width: u16,
        render: impl FnOnce() -> (Vec<Line<'static>>, usize),
    ) -> Arc<Rendered> {
        let mut entries = self.entries.borrow_mut();
        if let Some((cached, rendered)) = entries.get(&id) {
            if *cached == key && rendered.width == width {
                return rendered.clone();
            }
        }
        let (lines, head) = render();
        let rendered = Rendered::new(lines, head, width);
        entries.insert(id, (key, rendered.clone()));
        rendered
    }

    /// Drop the entries of messages no longer shown, after a session switch.
    pub(super) fn retain(&self, messages: &[DisplayMessage]) {
        let mut entries = self.entries.borrow_mut();
        if entries.len() > messages.len() {
            let shown: HashSet<Uuid> = messages.iter().map(|m| m.id).collect();
            entries.retain(|id, _| shown.contains(id));
        }
    }
}

/// The transcript as one frame shows it.
#[derive(Debug, Default)]
pub(super) struct ChatView {
    entries: Vec<(Uuid, Arc<Rendered>)>,
    height: usize,
    /// First row on screen, counted from the top of the transcript.
    top: usize,
    /// Whether the newest output is on screen because the view follows it.
    pub following: bool,
}

impl ChatView {
    pub fn new(entries: Vec<(Uuid, Arc<Rendered>)>, height: usize, scroll: ScrollState) -> Self {
        let mut view = Self {
            entries,
            height,
            top: 0,
            following: true,
        };
        view.top = view.max_top();
        if let Some(top) = view.row_of(scroll) {
            view.top = top;
            view.following = false;
        }
        view
    }

    /// The first row on screen when the end of the transcript is.
    fn max_top(&self) -> usize {
        let total: usize = self.entries.iter().map(|(_, e)| e.height()).sum();
        total.saturating_sub(self.height)
    }

    /// The row `scroll` is anchored to. None when it follows, or when its
    /// entry is gone.
    fn row_of(&self, scroll: ScrollState) -> Option<usize> {
        let ScrollState::Anchored { entry, line, row } = scroll else {
            return None;
        };
        let mut above = 0;
        for (id, rendered) in &self.entries {
            if *id == entry {
                let line = (line + rendered.head as isize)
                    .clamp(0, rendered.rows.len().saturating_sub(1) as isize)
                    as usize;
                let rows = rendered.rows.get(line).copied().unwrap_or(1);
                let before: usize = rendered.rows[..line].iter().sum();
                return Some(above + before + row.min(rows - 1));
            }
            above += rendered.height();
        }
        None
    }

    /// What is at `top`, to stay there.
    fn anchor(&self, mut top: usize) -> ScrollState {
        for (id, rendered) in &self.entries {
            for (line, rows) in rendered.rows.iter().enumerate() {
                if top < *rows {
                    return ScrollState::Anchored {
                        entry: *id,
                        line: line as isize - rendered.head as isize,
                        row: top,
                    };
                }
                top -= rows;
            }
        }
        ScrollState::Follow
    }

    /// The lines on screen, and the rows of the first one to skip.
    pub fn visible(&self) -> (Vec<Line<'static>>, u16) {
        let mut skip = self.top;
        let mut left = self.height;
        let mut lines = Vec::new();
        for (_, rendered) in &self.entries {
            if lines.is_empty() && skip >= rendered.height() {
                skip -= rendered.height();
                continue;
            }
            for (line, rows) in rendered.lines.iter().zip(&rendered.rows) {
                if left == 0 {
                    break;
                }
                if lines.is_empty() && skip >= *rows {
                    skip -= rows;
                    continue;
                }
                let shown = if lines.is_empty() { rows - skip } else { *rows };
                left = left.saturating_sub(shown);
                lines.push(line.clone());
            }
        }
        (lines, u16::try_from(skip).unwrap_or(u16::MAX))
    }
}

impl App {
    /// Back to the newest output.
    pub(super) fn follow_output(&mut self) {
        self.scroll = ScrollState::Follow;
        self.unseen_output = false;
    }

    /// Something was added to the transcript.
    pub(super) fn transcript_grew(&mut self) {
        self.unseen_output = self.scroll != ScrollState::Follow;
    }

    pub(super) fn scroll_page_up(&mut self) {
        let view = self.chat_view.borrow();
        if view.max_top() > 0 {
            self.scroll = view.anchor(view.top.saturating_sub(PAGE));
        }
    }

    pub(super) fn scroll_page_down(&mut self) {
        let view = self.chat_view.borrow();
        let top = view.top + PAGE;
        if top >= view.max_top() {
            drop(view);
            self.follow_output();
        } else {
            self.scroll = view.anchor(top);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> TranscriptBlock {
        TranscriptBlock::Text(text.to_string())
    }

    fn reply(texts: &[&str]) -> LiveReply {
        let mut reply = LiveReply::default();
        for text in texts {
            reply.push(AgentEvent::NextReply);
            for part in text.split_inclusive(' ') {
                reply.push(AgentEvent::Text(part.to_string()));
            }
        }
        reply
    }

    #[test]
    fn what_was_written_between_tool_calls_stays() {
        let reply = reply(&["Let me look.", "It is fixed."]);
        assert_eq!(
            reply.finish("It is fixed.\n\n_limit reached_".into()),
            (
                vec![text("Let me look.")],
                "It is fixed.\n\n_limit reached_".into()
            )
        );
    }

    #[test]
    fn an_answer_that_was_not_streamed_replaces_nothing() {
        let mut reply = reply(&["Let me look."]);
        reply.push(AgentEvent::NextReply);
        assert_eq!(
            reply.clone().finish("Out of rounds.".into()),
            (vec![text("Let me look.")], "Out of rounds.".into())
        );
        // The last call failed: the reply before it is the answer.
        assert_eq!(
            reply.finish("Let me look.".into()),
            (vec![], "Let me look.".into())
        );
    }

    #[test]
    fn an_empty_answer_leaves_what_was_streamed() {
        assert_eq!(
            reply(&["", "Half a rep"]).finish(String::new()),
            (vec![], "Half a rep".into())
        );
        assert_eq!(
            LiveReply::default().finish(String::new()),
            (vec![], String::new())
        );
    }

    fn view(lines: &[&'static str], width: u16, height: usize, scroll: ScrollState) -> ChatView {
        let lines = lines.iter().map(|l| Line::from(*l)).collect();
        ChatView::new(
            vec![(Uuid::nil(), Rendered::new(lines, 1, width))],
            height,
            scroll,
        )
    }

    fn first(view: &ChatView) -> (String, u16) {
        let (lines, skip) = view.visible();
        (lines[0].to_string(), skip)
    }

    #[test]
    fn an_anchor_survives_a_resize_and_a_change_above_the_text() {
        let text = ["title", "aaaa bbbb cccc dddd", "", "the end", "x", "y"];
        let wide = view(&text, 40, 3, ScrollState::Follow);
        assert_eq!(first(&wide), ("the end".into(), 0));
        let scroll = wide.anchor(3);

        let narrow = view(&text, 5, 3, scroll);
        assert_eq!(first(&narrow), ("the end".into(), 0));

        let lines = ["title", "thinking", "aaaa bbbb cccc dddd", "", "the end"];
        let lines = lines.iter().map(|l| Line::from(*l)).collect();
        let taller = ChatView::new(vec![(Uuid::nil(), Rendered::new(lines, 2, 40))], 3, scroll);
        assert_eq!(first(&taller), ("the end".into(), 0));
    }

    #[test]
    fn a_view_can_start_inside_a_wrapped_line() {
        let text = ["title", "aaaa bbbb cccc dddd", "end"];
        let narrow = view(&text, 5, 3, ScrollState::Follow);
        assert_eq!(first(&narrow), ("aaaa bbbb cccc dddd".into(), 2));
        assert_eq!(narrow.row_of(narrow.anchor(narrow.top)), Some(narrow.top));
    }
}

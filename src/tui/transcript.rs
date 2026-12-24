//! The chat transcript: what a reply is made of, its rendered lines, and
//! which part of it is on screen (docs/tui-redesign.md §5.2).

use super::app::{App, DisplayMessage};
use crate::llm::agent::{AgentEvent, ToolOutcome, ToolStatus};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthStr;
use uuid::Uuid;

/// A part of a reply, in the order it was produced.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TranscriptBlock {
    /// What the model wrote in one go, between two of its tool calls.
    Text(String),
    Tool(ToolLine),
    /// The tool calls of a stored reply, of which only a summary is kept.
    Log(String),
}

impl TranscriptBlock {
    pub(super) fn is_blank(&self) -> bool {
        matches!(self, Self::Text(text) if text.trim().is_empty())
    }
}

/// A tool call, from its start on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ToolLine {
    pub call_id: String,
    pub name: String,
    pub target: Option<String>,
    pub state: ToolState,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ToolState {
    Running { since: Instant },
    Done(ToolOutcome),
}

/// What a reply in progress is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing<'a> {
    Thinking,
    Writing,
    Running(&'a str),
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
            AgentEvent::ToolStarted {
                call_id,
                name,
                target,
            } => {
                self.open = false;
                self.blocks.push(TranscriptBlock::Tool(ToolLine {
                    call_id,
                    name,
                    target,
                    state: ToolState::Running {
                        since: Instant::now(),
                    },
                }));
            }
            AgentEvent::ToolFinished { call_id, outcome } => {
                // Some servers number the calls of each reply from the start:
                // the call meant is the one still running.
                let call = self.running().find(|tool| tool.call_id == call_id);
                // None when it started while another session was on screen.
                if let Some(call) = call {
                    call.state = ToolState::Done(outcome);
                }
            }
            // For the drawer (see `App::agent_event`).
            AgentEvent::FilesChanged(_)
            | AgentEvent::SubAgentChanged(_)
            | AgentEvent::ContextCompacted { .. } => {}
            AgentEvent::Text(text) => match self.blocks.last_mut() {
                Some(TranscriptBlock::Text(last)) if self.open => last.push_str(&text),
                _ => {
                    self.blocks.push(TranscriptBlock::Text(text));
                    self.open = true;
                }
            },
        }
    }

    fn running(&mut self) -> impl Iterator<Item = &mut ToolLine> {
        self.blocks.iter_mut().filter_map(|block| match block {
            TranscriptBlock::Tool(tool) if matches!(tool.state, ToolState::Running { .. }) => {
                Some(tool)
            }
            _ => None,
        })
    }

    /// The tool of a call in progress.
    pub fn name_of(&self, call_id: &str) -> Option<&str> {
        self.blocks.iter().find_map(|block| match block {
            TranscriptBlock::Tool(tool)
                if tool.call_id == call_id && matches!(tool.state, ToolState::Running { .. }) =>
            {
                Some(tool.name.as_str())
            }
            _ => None,
        })
    }

    /// The user allowed the call in progress: its time counts from now on.
    pub fn allowed(&mut self) {
        for tool in self.running() {
            tool.state = ToolState::Running {
                since: Instant::now(),
            };
        }
    }

    pub fn doing(&self) -> Doing<'_> {
        let running = self.blocks.iter().rev().find_map(|block| match block {
            TranscriptBlock::Tool(tool) if matches!(tool.state, ToolState::Running { .. }) => {
                Some(tool.name.as_str())
            }
            _ => None,
        });
        match running {
            Some(name) => Doing::Running(name),
            None if self.open => Doing::Writing,
            None => Doing::Thinking,
        }
    }

    /// The blocks before the final text, and that text. `text` is the answer
    /// as the agent reports it: it takes the place of the block it was
    /// streamed as. Everything else that was on screen stays.
    pub fn finish(mut self, text: String) -> (Vec<TranscriptBlock>, String) {
        for tool in self.running() {
            tool.state = ToolState::Done(ToolOutcome {
                status: ToolStatus::Cancelled,
                summary: None,
                diff: None,
                tail: Vec::new(),
                elapsed: Duration::ZERO,
            });
        }
        let mut content = text;
        match self.blocks.last() {
            Some(TranscriptBlock::Text(last)) => {
                let streamed =
                    self.open || (!last.trim().is_empty() && content.starts_with(last.trim_end()));
                if content.trim().is_empty() {
                    content = last.clone();
                    self.blocks.pop();
                } else if streamed {
                    self.blocks.pop();
                }
            }
            // The run ended with its tools: the answer is what was written
            // before them, and stays there.
            Some(_) => {
                let said = self.blocks.iter().rev().find_map(|block| match block {
                    TranscriptBlock::Text(said) if !block.is_blank() => Some(said.trim_end()),
                    _ => None,
                });
                if let Some(more) = said.and_then(|said| content.strip_prefix(said)) {
                    content = more.trim_start().to_string();
                }
            }
            None => {}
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

/// `line` in rows of at most `width` columns, broken after a space when there
/// is one. Styles are kept; a tab becomes four spaces.
pub(super) fn wrap_line(line: &Line<'_>, width: usize) -> Vec<Line<'static>> {
    let spans = line.spans.iter().map(|span| {
        let text = span.content.replace('\t', "    ");
        Span::styled(text, line.style.patch(span.style))
    });
    let spans: Vec<_> = spans.collect();
    let cells: Vec<_> = spans
        .iter()
        .flat_map(|span| span.styled_graphemes(Style::default()))
        .collect();
    let width = width.max(1);
    let row = |cells: &[ratatui::text::StyledGrapheme<'_>]| {
        let mut row: Vec<Span<'static>> = Vec::new();
        for cell in cells {
            match row.last_mut() {
                Some(last) if last.style == cell.style => {
                    last.content.to_mut().push_str(cell.symbol)
                }
                _ => row.push(Span::styled(cell.symbol.to_string(), cell.style)),
            }
        }
        Line::from(row)
    };
    let is_space = |i: usize| cells[i].symbol.chars().all(char::is_whitespace);

    let mut rows = Vec::new();
    let (mut start, mut used) = (0, 0);
    // Where the row can end: after a word, never inside the indentation.
    let mut after_word = None;
    let mut i = 0;
    while i < cells.len() {
        let columns = cells[i].symbol.width();
        if i > start && is_space(i) && !is_space(i - 1) {
            after_word = Some(i);
        }
        if used + columns <= width || i == start {
            used += columns;
            i += 1;
            continue;
        }
        let end = after_word.take().unwrap_or(i);
        rows.push(row(&cells[start..end]));
        start = end;
        while start < cells.len() && start < i.max(end + 1) && is_space(start) {
            start += 1;
        }
        i = start;
        used = 0;
    }
    if start < cells.len() || rows.is_empty() {
        rows.push(row(&cells[start..]));
    }
    rows
}

/// Columns the bar beside an entry takes.
pub(super) const BAR_WIDTH: u16 = 2;

/// An entry's lines, wrapped, under a blank row and beside a bar.
#[derive(Debug)]
pub(super) struct Rendered {
    /// The rows each line takes.
    lines: Vec<Vec<Line<'static>>>,
    /// Lines above the text: the blank one, the title, the thinking block.
    head: usize,
    width: u16,
}

impl Rendered {
    /// `head`: how many of `lines` are above the text.
    pub fn new(lines: Vec<Line<'static>>, head: usize, width: u16, bar: Style) -> Arc<Self> {
        let room = width.saturating_sub(BAR_WIDTH) as usize;
        let mut wrapped = vec![vec![Line::default()]];
        wrapped.extend(lines.iter().map(|line| {
            let mut rows = wrap_line(line, room);
            for row in &mut rows {
                row.spans.insert(0, Span::styled("▎ ", bar));
            }
            rows
        }));
        Arc::new(Self {
            lines: wrapped,
            head: head + 1,
            width,
        })
    }

    fn height(&self) -> usize {
        self.lines.iter().map(Vec::len).sum()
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
        bar: Style,
        render: impl FnOnce() -> (Vec<Line<'static>>, usize),
    ) -> Arc<Rendered> {
        let mut entries = self.entries.borrow_mut();
        if let Some((cached, rendered)) = entries.get(&id) {
            if *cached == key && rendered.width == width {
                return rendered.clone();
            }
        }
        let (lines, head) = render();
        let rendered = Rendered::new(lines, head, width, bar);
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
                    .clamp(0, rendered.lines.len().saturating_sub(1) as isize)
                    as usize;
                let rows = rendered.lines[line].len();
                let before: usize = rendered.lines[..line].iter().map(Vec::len).sum();
                return Some(above + before + row.min(rows - 1));
            }
            above += rendered.height();
        }
        None
    }

    /// What is at `top`, to stay there.
    fn anchor(&self, mut top: usize) -> ScrollState {
        for (id, rendered) in &self.entries {
            for (line, rows) in rendered.lines.iter().enumerate() {
                let rows = rows.len();
                if top < rows {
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

    /// The rows on screen.
    pub fn visible(&self) -> Vec<Line<'static>> {
        let mut skip = self.top;
        let mut rows = Vec::with_capacity(self.height);
        for (_, rendered) in &self.entries {
            if skip >= rendered.height() {
                skip -= rendered.height();
                continue;
            }
            let entry = rendered.lines.iter().flatten().skip(skip);
            rows.extend(entry.take(self.height - rows.len()).cloned());
            skip = 0;
            if rows.len() == self.height {
                break;
            }
        }
        rows
    }

    /// How far Page Up and Page Down move: what was at the edge stays on
    /// screen.
    fn page(&self) -> usize {
        self.height.saturating_sub(2).max(1)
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
        let page = self.chat_view.borrow().page();
        self.scroll_up(page);
    }

    pub(super) fn scroll_page_down(&mut self) {
        let page = self.chat_view.borrow().page();
        self.scroll_down(page);
    }

    pub(super) fn scroll_up(&mut self, rows: usize) {
        let view = self.chat_view.borrow();
        if view.max_top() > 0 {
            self.scroll = view.anchor(view.top.saturating_sub(rows));
        }
    }

    pub(super) fn scroll_down(&mut self, rows: usize) {
        let view = self.chat_view.borrow();
        let top = view.top + rows;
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

    fn entry(lines: &[&'static str], head: usize, width: u16) -> (Uuid, Arc<Rendered>) {
        let lines = lines.iter().map(|l| Line::from(*l)).collect();
        // Two more columns for the bar.
        let rendered = Rendered::new(lines, head, width + 2, Style::default());
        (Uuid::nil(), rendered)
    }

    fn view(lines: &[&'static str], width: u16, height: usize, scroll: ScrollState) -> ChatView {
        ChatView::new(vec![entry(lines, 1, width)], height, scroll)
    }

    fn first(view: &ChatView) -> String {
        view.visible()[0].to_string()
    }

    #[test]
    fn an_anchor_survives_a_resize_and_a_change_above_the_text() {
        let text = ["title", "aaaa bbbb cccc dddd", "", "the end", "x", "y"];
        let wide = view(&text, 40, 3, ScrollState::Follow);
        assert_eq!(first(&wide), "▎ the end");
        let scroll = wide.anchor(4);

        let narrow = view(&text, 5, 3, scroll);
        assert_eq!(first(&narrow), "▎ the");

        let lines = ["title", "thinking", "aaaa bbbb cccc dddd", "", "the end"];
        let taller = ChatView::new(vec![entry(&lines, 2, 40)], 1, scroll);
        assert_eq!(first(&taller), "▎ the end");
    }

    #[test]
    fn a_view_can_start_inside_a_wrapped_line() {
        let text = ["title", "aaaa bbbb cccc dddd", "end"];
        let narrow = view(&text, 5, 3, ScrollState::Follow);
        assert_eq!(first(&narrow), "▎ cccc");
        assert_eq!(narrow.row_of(narrow.anchor(narrow.top)), Some(narrow.top));
    }

    #[test]
    fn every_wrapped_row_has_the_bar_and_fits() {
        let line = "    let x = 漢字漢字 + \tsomething_much_longer_than_the_row; // end";
        for width in 3..60 {
            let (_, rendered) = entry(&[line], 0, width);
            let rows: Vec<String> = rendered.lines[1].iter().map(Line::to_string).collect();
            for row in &rows {
                assert!(row.starts_with("▎ "), "{rows:?}");
                assert!(row.width() <= width as usize + 2, "{width}: {rows:?}");
            }
            let words = |text: &str| -> String { text.split_whitespace().collect() };
            let text: String = rows.iter().map(|r| &r["▎ ".len()..]).collect();
            assert_eq!(words(&text), words(line), "{width}");
        }
        let rows = wrap_line(&Line::from("    indented words"), 14);
        assert_eq!(rows[0].to_string(), "    indented");
        assert_eq!(wrap_line(&Line::default(), 10).len(), 1);
    }
}

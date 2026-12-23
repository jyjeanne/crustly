//! The list every list screen is drawn with.

use crate::tui::app::App;
use crate::tui::layout::Size;
use crate::tui::review::Position;
use crate::tui::text;
use crate::tui::transcript::wrap_line;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

/// An item: its rows, and what unfolds under them while it is chosen.
#[derive(Default)]
pub(in crate::tui) struct Item<'a> {
    /// Titled above the first item of each group.
    pub group: Option<String>,
    pub lines: Vec<Line<'a>>,
    pub body: Vec<Line<'a>>,
}

impl<'a> From<Line<'a>> for Item<'a> {
    fn from(line: Line<'a>) -> Self {
        Self {
            lines: vec![line],
            ..Default::default()
        }
    }
}

/// What a list screen shows.
#[derive(Default)]
pub(in crate::tui) struct List<'a> {
    /// Above the items.
    pub head: Vec<Line<'a>>,
    pub items: Vec<Item<'a>>,
    pub selected: usize,
    /// Set when an item can be taller than the screen.
    pub position: Option<&'a Position>,
    /// Below the items. Its last rows are the last to go.
    pub foot: Vec<Line<'a>>,
    /// About the chosen item: on the right of a wide terminal, else below.
    pub details: Vec<Line<'a>>,
}

struct Row {
    line: Line<'static>,
    chosen: bool,
}

/// Draw `list`. The items scroll so that the chosen one is on screen; what is
/// above and below them stays, and gives way only when fewer than three rows
/// would be left for the items.
pub(in crate::tui) fn render_list(f: &mut Frame, app: &App, mut area: Rect, mut list: List<'_>) {
    let t = &app.theme;
    if !list.details.is_empty() && Size::of(f.area()) == Size::Wide {
        let width = area.width * 2 / 5;
        area.width -= width;
        let beside = Rect {
            x: area.right(),
            width,
            ..area
        };
        let block = Block::new()
            .borders(Borders::LEFT)
            .border_style(t.fg(t.border))
            .padding(ratatui::widgets::Padding::horizontal(1));
        let rows = wrapped(&list.details, block.inner(beside).width);
        f.render_widget(Paragraph::new(rows).block(block), beside);
        list.details.clear();
    }

    let height = area.height as usize;
    let head = wrapped(&list.head, area.width);
    let mut foot = wrapped(&list.foot, area.width);
    if !list.details.is_empty() {
        let mut details = wrapped(&list.details, area.width);
        details.truncate(height / 2);
        details.insert(0, Line::default());
        details.append(&mut foot);
        foot = details;
    }

    let mut rows: Vec<Row> = Vec::new();
    let mut group = None;
    let (mut start, mut end) = (0, 0);
    for (index, item) in list.items.iter().enumerate() {
        let first = rows.len();
        if item.group.is_some() && item.group != group {
            group.clone_from(&item.group);
            if index > 0 {
                rows.push(plain(Line::default()));
            }
            let title = item.group.clone().unwrap_or_default();
            rows.push(plain(Line::styled(title, t.bold(t.text_muted))));
        }
        let chosen = index == list.selected;
        let room = area.width.saturating_sub(2);
        for mut line in wrapped(&item.lines, room) {
            let mark = if chosen { "▌ " } else { "  " };
            line.spans.insert(0, Span::styled(mark, t.fg(t.accent)));
            rows.push(Row { line, chosen });
        }
        if chosen {
            for mut line in wrapped(&item.body, room) {
                line.spans.insert(0, Span::raw("  "));
                rows.push(plain(line));
            }
            (start, end) = (first, rows.len());
        }
    }

    let least = rows.len().min(3);
    let head_rows = head.len().min(height.saturating_sub(least));
    let foot_rows = foot.len().min(height.saturating_sub(head_rows + least));
    let room = height - head_rows - foot_rows;
    // The whole item, or as much of it from where the user scrolled to.
    let hidden = (end - start).saturating_sub(room);
    let offset = list.position.map_or(0, |p| p.drawn(hidden, room));
    let top = end.saturating_sub(room).min(start) + offset;

    let mut y = area.y;
    let mut draw = |f: &mut Frame, line: &Line<'_>, chosen: bool| {
        f.buffer_mut().set_line(area.x, y, line, area.width);
        if chosen {
            let row = Rect {
                y,
                height: 1,
                ..area
            };
            f.buffer_mut().set_style(row, t.chosen());
        }
        y += 1;
    };
    for line in &head[..head_rows] {
        draw(f, line, false);
    }
    for row in rows.iter().skip(top).take(room) {
        draw(f, &row.line, row.chosen);
    }
    for line in &foot[foot.len() - foot_rows..] {
        draw(f, line, false);
    }
}

fn plain(line: Line<'static>) -> Row {
    Row {
        line,
        chosen: false,
    }
}

fn wrapped(lines: &[Line<'_>], width: u16) -> Vec<Line<'static>> {
    let rows = lines.iter().flat_map(|line| wrap_line(line, width.into()));
    rows.collect()
}

/// The filter, while there is one.
pub(super) fn filter_line(app: &App) -> Vec<Line<'static>> {
    let (t, filter) = (&app.theme, &app.filter);
    if !filter.typing && filter.query.is_empty() {
        return Vec::new();
    }
    let mut spans = vec![
        Span::styled("/ ", t.bold(t.accent)),
        Span::styled(text::visible(&filter.query), t.text()),
    ];
    if filter.typing {
        spans.push(Span::styled("█", t.fg(t.accent)));
    }
    vec![Line::from(spans), Line::default()]
}

/// What a list without items says: that nothing matches the filter, or `empty`.
pub(super) fn nothing(app: &App, empty: &str) -> Line<'static> {
    let query = &app.filter.query;
    let says = if query.is_empty() {
        empty.to_string()
    } else {
        format!("Nothing matches \"{query}\". Esc clears the filter.")
    };
    Line::styled(says, app.theme.muted())
}

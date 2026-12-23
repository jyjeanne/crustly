//! The list every list screen is drawn with.

use ratatui::{
    layout::Rect,
    text::Line,
    widgets::{Block, Paragraph, Wrap},
    Frame,
};

/// What a list screen shows: the lines above the items, the items, the lines
/// below.
pub(super) struct List<'a> {
    pub head: Vec<Line<'a>>,
    pub items: Vec<Vec<Line<'a>>>,
    pub selected: usize,
    pub foot: Vec<Line<'a>>,
}

/// Draw `list` in `block`. The items scroll so that the selected one is on
/// screen, whatever wraps; the lines above and below them stay, and give way
/// only when fewer than three rows would be left for the items.
pub(super) fn render_list(f: &mut Frame, area: Rect, block: Block<'_>, list: List<'_>) {
    let mut inner = block.inner(area);
    let rows = |lines: &[Line<'_>]| {
        Paragraph::new(lines.to_vec())
            .wrap(Wrap { trim: false })
            .line_count(inner.width.max(1))
    };
    let heights: Vec<usize> = list.items.iter().map(|item| rows(item)).collect();
    let total: usize = heights.iter().sum();
    let height = inner.height as usize;
    let head_rows = rows(&list.head).min(height.saturating_sub(total.min(3)));
    let foot_rows = rows(&list.foot).min(height.saturating_sub(head_rows + total.min(3)));
    let room = height - head_rows - foot_rows;

    let start: usize = heights.iter().take(list.selected).sum();
    let end = start + heights.get(list.selected).copied().unwrap_or(0);
    let top = end.saturating_sub(room).min(start);
    let block = if total > room {
        block.title_bottom(format!(" {}/{} ", list.selected + 1, list.items.len()))
    } else {
        block
    };

    f.render_widget(block, area);
    let items = list.items.into_iter().flatten().collect();
    for (lines, rows, top) in [
        (list.head, head_rows, 0),
        (items, total.min(room), top),
        (list.foot, foot_rows, 0),
    ] {
        let part = Rect {
            height: rows as u16,
            ..inner
        };
        let text = Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((u16::try_from(top).unwrap_or(u16::MAX), 0));
        f.render_widget(text, part);
        inner.y += part.height;
        inner.height -= part.height;
    }
}

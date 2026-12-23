//! The `/memories` screen.

use super::list::{render_list, List};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders},
    Frame,
};

/// The `/memories` screen: a filtered list, the selected memory's details
/// and history, and the status line.
pub(super) fn render_memory(f: &mut Frame, app: &App, area: Rect) {
    use crate::memory::model::{MemoryScope, MemoryStatus};
    use crate::tui::app::visible_memories;

    let view = &app.memory_view;
    let visible = visible_memories(view);

    let inner_width = area.width.saturating_sub(2) as usize;
    let mut lines: Vec<Line> = Vec::new();
    let mut items: Vec<Vec<Line>> = Vec::new();
    lines.push(Line::from(Span::styled(
        "Memories (↑/↓ move · Enter details · f scope · c category · / search · a approve · r reject · d forget · Esc close)",
        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    )));
    let scope = ["all", "project", "global"][view.scope as usize % 3];
    let category = view.category.map(|c| c.as_str()).unwrap_or("any");
    let search = if let Some(typing) = &view.typing {
        format!("typing: {typing}_")
    } else if view.query.is_empty() {
        "no search".to_string()
    } else {
        format!("search: \"{}\"", view.query)
    };
    lines.push(Line::from(Span::styled(
        format!(
            "scope: {scope} · category: {category} · {search} · {}",
            view.embedding
        ),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(""));

    if visible.is_empty() {
        lines.push(Line::from(Span::styled(
            "No memories match. Use /remember <text> to add one.",
            Style::default().fg(Color::DarkGray),
        )));
    }
    // Id, scope, category and status take this many columns before the text.
    const ROW_PREFIX: usize = 2 + 8 + 1 + 7 + 1 + 10 + 1 + 8 + 1;
    let text_width = inner_width.saturating_sub(ROW_PREFIX).max(10);
    for (idx, memory) in visible.iter().enumerate() {
        let selected = idx == view.selected;
        let prefix = if selected { "> " } else { "  " };
        let scope_name = match memory.scope {
            MemoryScope::Global => "global",
            MemoryScope::Project(_) => "project",
        };
        let status = memory.status.as_str();
        let style = if selected {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else if memory.status == MemoryStatus::Pending {
            Style::default().fg(Color::Magenta)
        } else {
            Style::default().fg(Color::White)
        };
        items.push(vec![Line::from(Span::styled(
            format!(
                "{prefix}{} {:<7} {:<10} {:<8} {}",
                &memory.id.simple().to_string()[..8],
                scope_name,
                memory.category.as_str(),
                status,
                one_line(&memory.content, text_width)
            ),
            style,
        ))]);
    }

    let mut foot: Vec<Line> = Vec::new();
    if view.detail {
        if let Some(memory) = visible.get(view.selected) {
            foot.push(Line::from(""));
            foot.push(Line::from(Span::styled(
                format!(
                    "Id {} · importance {}/5 · source {:?} · created {} · updated {} · recalled {} times",
                    memory.id,
                    memory.importance,
                    memory.source,
                    memory.created_at.format("%Y-%m-%d %H:%M"),
                    memory.updated_at.format("%Y-%m-%d %H:%M"),
                    memory.recall_count
                ),
                Style::default().fg(Color::DarkGray),
            )));
            foot.push(Line::from(memory.content.clone()));
            for (event, actor, at) in &view.history {
                foot.push(Line::from(Span::styled(
                    format!("  {at}  {event} by {actor}"),
                    Style::default().fg(Color::DarkGray),
                )));
            }
        }
    }

    if !view.note.is_empty() {
        let colour = if view.confirm_forget {
            Color::Red
        } else {
            Color::Green
        };
        foot.push(Line::from(""));
        foot.push(Line::from(Span::styled(
            view.note.clone(),
            Style::default().fg(colour),
        )));
    }

    render_list(
        f,
        area,
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " /memories ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        List {
            head: lines,
            items,
            selected: view.selected,
            foot,
        },
    );
}

/// `text` on one line of at most `width` characters, cut with "…".
fn one_line(text: &str, width: usize) -> String {
    let flat = text.replace(['\n', '\r'], " ");
    if flat.chars().count() <= width {
        flat
    } else {
        let mut cut: String = flat.chars().take(width.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn the_memories_screen_shows_its_filters_and_the_memory() {
        use crate::memory::model::{
            Memory, MemoryCategory, MemoryScope, MemorySource, MemoryStatus,
        };
        let mut app = test_app().await;
        app.mode = AppMode::Memory;
        app.memory_view.rows = vec![Memory {
            id: uuid::Uuid::new_v4(),
            scope: MemoryScope::Global,
            category: MemoryCategory::Preference,
            content: "Prefers short answers".to_string(),
            source: MemorySource::User,
            importance: 4,
            status: MemoryStatus::Active,
            superseded_by: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_recalled_at: None,
            recall_count: 0,
            expires_at: None,
        }];
        app.memory_view.embedding = "embeddings: off (keyword recall only)".to_string();
        let screen = render_to_string(&app, 160, 30);
        assert!(screen.contains("/memories"), "{screen}");
        assert!(screen.contains("scope: all"), "{screen}");
        assert!(screen.contains("Prefers short answers"), "{screen}");
        assert!(screen.contains("keyword recall only"), "{screen}");
    }

    /// A list longer than the screen scrolls with the selection.
    #[tokio::test]
    async fn the_memories_screen_scrolls_to_the_selection() {
        use crate::memory::model::{
            Memory, MemoryCategory, MemoryScope, MemorySource, MemoryStatus,
        };
        let mut app = test_app().await;
        app.mode = AppMode::Memory;
        app.memory_view.rows = (0..40)
            .map(|i| Memory {
                id: uuid::Uuid::new_v4(),
                scope: MemoryScope::Global,
                category: MemoryCategory::Fact,
                content: format!("Rule {i:02} {}", "with a long tail of words ".repeat(10)),
                source: MemorySource::User,
                importance: 3,
                status: MemoryStatus::Active,
                superseded_by: None,
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
                last_recalled_at: None,
                recall_count: 0,
                expires_at: None,
            })
            .collect();
        app.memory_view.selected = 39;
        let screen = render_to_string(&app, 120, 24);
        assert!(
            screen.contains("Rule 39"),
            "the selection is on screen: {screen}"
        );
        assert!(
            !screen.contains("Rule 00"),
            "the top scrolled away: {screen}"
        );
        assert!(screen.contains("40/40"), "the position is shown: {screen}");
    }
}

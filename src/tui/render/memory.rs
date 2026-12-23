//! The `/memories` screen.

use super::list::{filter_line, nothing, render_list, Item, List};
use crate::memory::model::{MemoryScope, MemoryStatus};
use crate::tui::app::App;
use crate::tui::layout::Size;
use crate::tui::memories::visible_memories;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

/// What makes the list shorter, and how memories are compared.
fn filters(app: &App) -> Vec<Line<'static>> {
    let t = &app.theme;
    let view = &app.memory_view;
    let scope = ["all", "project", "global"][view.scope as usize % 3];
    let category = view.category.map_or("any", |c| c.as_str());
    let mut filters = vec![Line::from(vec![
        Span::styled("Scope ", t.muted()),
        Span::styled(scope, t.bold(t.text)),
        Span::styled("   Category ", t.muted()),
        Span::styled(category, t.bold(t.text)),
    ])];
    let recall = view.embedding.as_deref().unwrap_or("keyword recall only");
    filters.push(Line::styled(recall.to_string(), t.muted()));
    filters
}

/// A filtered list, the memories to review first, and the chosen one's text
/// and history.
pub(super) fn render_memory(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let view = &app.memory_view;
    if view.off {
        let says = [
            "Long-term memory is off.",
            "To turn it on, set `long_term = true` under [memory] in config.toml, then restart.",
        ];
        let head = says.map(|line| Line::styled(line, t.muted())).to_vec();
        let list = List {
            head,
            ..Default::default()
        };
        return render_list(f, app, area, list);
    }

    let visible = visible_memories(view, &app.filter.query);
    let mut head = filters(app);
    head.push(Line::default());
    head.extend(filter_line(app));
    if visible.is_empty() {
        let narrowed = view.scope != 0 || view.category.is_some();
        head.push(nothing(
            app,
            if narrowed {
                "Nothing in this scope and category. f and c change them."
            } else {
                "No memories yet. Press n, or type /remember in the chat."
            },
        ));
    }
    let items = visible.iter().map(|memory| {
        let group = match memory.status {
            MemoryStatus::Pending => "To review: not used until you approve",
            _ => "In use",
        };
        let scope = match memory.scope {
            MemoryScope::Global => "global",
            MemoryScope::Project(_) => "project",
        };
        let about = format!("{scope:<8}{:<11}", memory.category.as_str());
        let room = (area.width as usize).saturating_sub(about.len() + 3);
        let room = match Size::of(f.area()) {
            // The details are beside the list.
            Size::Wide => (area.width - area.width * 2 / 5) as usize - about.len() - 3,
            _ => room,
        };
        Item {
            group: Some(group.to_string()),
            lines: vec![Line::from(vec![
                Span::styled(about, t.muted()),
                Span::styled(
                    crate::tui::text::cut(&memory.content, room.max(5)),
                    t.text(),
                ),
            ])],
            ..Default::default()
        }
    });
    let items: Vec<_> = items.collect();

    let mut details = Vec::new();
    let chosen = visible.get(view.selected);
    let shown = view.detail || Size::of(f.area()) == Size::Wide;
    if let Some(memory) = chosen.filter(|_| shown) {
        let content = memory.content.lines();
        details.extend(content.map(|line| Line::styled(line.to_string(), t.text())));
        details.push(Line::default());
        let day = |at| app.local(at).format("%Y-%m-%d %H:%M");
        let times = match memory.recall_count {
            1 => "once".to_string(),
            n => format!("{n} times"),
        };
        for line in [
            format!("Importance {}/5, recalled {times}", memory.importance),
            format!("From {}", format!("{:?}", memory.source).to_lowercase()),
            format!("Updated {}", day(memory.updated_at)),
            format!("Id {}", memory.id),
        ] {
            details.push(Line::styled(line, t.muted()));
        }
        for (event, actor, at) in &view.history {
            let line = format!("{}  {event} by {actor}", day(*at));
            details.push(Line::styled(line, t.muted()));
        }
    }
    let mut foot = Vec::new();
    if !view.note.is_empty() {
        foot.push(Line::default());
        foot.push(Line::styled(view.note.clone(), t.fg(t.danger)));
    }
    let list = List {
        head,
        items,
        selected: view.selected,
        foot,
        details,
        ..Default::default()
    };
    render_list(f, app, area, list);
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
        let screen = render_to_string(&app, 160, 30);
        assert!(screen.contains("Memories"), "{screen}");
        assert!(screen.contains("Scope all"), "{screen}");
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

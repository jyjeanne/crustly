//! The help screen, made of the table of `keymap`.

use crate::tui::app::App;
use crate::tui::events::AppMode;
use crate::tui::keymap::{self, Group, Key, COMMANDS, KEYS};
use crate::tui::lists::holds;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use std::cell::Cell;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Keys,
    Commands,
    About,
}

const PAGES: [(Page, &str); 3] = [
    (Page::Keys, "Keys"),
    (Page::Commands, "Commands"),
    (Page::About, "About"),
];

/// State of the help screen.
#[derive(Debug, Clone, Default)]
pub struct HelpView {
    /// The screen to go back to.
    pub(in crate::tui) from: AppMode,
    pub page: Page,
    /// Rows scrolled down. None: to the keys of the screen it came from.
    pub scroll: Option<usize>,
    /// The first row, the last there can be and the rows there are, as of
    /// the last frame.
    shown: Cell<(usize, usize, usize)>,
}

impl HelpView {
    pub(in crate::tui) fn opened_from(from: AppMode) -> Self {
        Self {
            from,
            ..Default::default()
        }
    }
}

impl App {
    pub(in crate::tui) async fn handle_help_key(&mut self, event: KeyEvent) -> Result<()> {
        if self.filter_key(&event) {
            return Ok(());
        }
        if keymap::BACK.pressed(&event) {
            return self.toggle_help().await;
        }
        if keymap::TABS.pressed(&event) {
            let now = PAGES.iter().position(|(page, _)| *page == self.help.page);
            let step = if event.code == KeyCode::Left { 2 } else { 1 };
            self.help.page = PAGES[(now.unwrap_or(0) + step) % PAGES.len()].0;
            self.help.scroll = Some(0);
            return Ok(());
        }
        let (top, max, height) = self.help.shown.get();
        // Several keys can come between two frames.
        let top = self.help.scroll.unwrap_or(top).min(max);
        let page = height.saturating_sub(2).max(1);
        let to = match event.code {
            KeyCode::Up => top.saturating_sub(1),
            KeyCode::Down => top + 1,
            KeyCode::PageUp => top.saturating_sub(page),
            KeyCode::PageDown => top + page,
            KeyCode::Home => 0,
            KeyCode::End => max,
            _ => return Ok(()),
        };
        self.help.scroll = Some(to.min(max));
        Ok(())
    }
}

/// The names of the pages, the one on screen in brackets.
pub(super) fn tabs(app: &App) -> String {
    let names = PAGES.map(|(page, name)| {
        if page == app.help.page {
            format!("[{name}]")
        } else {
            name.to_string()
        }
    });
    names.join("  ")
}

/// The keys to list, by group: those this terminal can send and the search
/// leaves.
fn keys(app: &App, group: Group) -> Vec<&'static Key> {
    let query = &app.filter.query;
    let keys = KEYS.iter().filter(|key| {
        key.group == group
            && key.works(app.kitty_keyboard_protocol_active)
            && holds(query, &[key.label, key.help, group.title()])
    });
    keys.collect()
}

fn title(app: &App, group: Group) -> Line<'static> {
    let t = &app.theme;
    let from_there = Group::of(app.help.from) == Some(group);
    let color = if from_there { t.accent } else { t.accent_soft };
    Line::styled(group.title(), t.bold(color))
}

/// A name and what it is, the second from column `column` on.
fn entry(app: &App, name: &str, what: &str, column: usize) -> Line<'static> {
    let t = &app.theme;
    let gap = column.saturating_sub(name.width()).max(1);
    Line::from(vec![
        Span::styled(name.to_string(), t.bold(t.text)),
        Span::raw(" ".repeat(gap)),
        Span::styled(what.to_string(), t.muted()),
    ])
}

/// One key per row, and the row the group in focus starts at.
fn long_list(app: &App) -> (Vec<Line<'static>>, usize) {
    let mut lines = Vec::new();
    let mut focus = 0;
    for group in Group::ALL {
        let keys = keys(app, group);
        if keys.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        if Group::of(app.help.from) == Some(group) {
            focus = lines.len();
        }
        lines.push(title(app, group));
        lines.extend(keys.iter().map(|key| entry(app, key.label, key.help, 13)));
    }
    (lines, focus)
}

/// The keys in 80 columns and 22 rows: those of the chat in two columns, the
/// other groups a row each.
fn compact(app: &App) -> Vec<Line<'static>> {
    let t = &app.theme;
    let mut chat = Vec::new();
    for group in [Group::Global, Group::Chat] {
        chat.push(title(app, group));
        // Keys that do the same share a row.
        let keys = keys(app, group);
        chat.extend(keys.chunk_by(|a, b| a.help == b.help).map(|same| {
            let labels: Vec<_> = same.iter().map(|key| key.label).collect();
            entry(app, &labels.join(" / "), same[0].help, 13)
        }));
    }
    let right = chat.split_off(chat.len().div_ceil(2));
    let mut right = right.into_iter();
    let mut lines: Vec<Line<'static>> = Vec::new();
    for mut line in chat {
        line.spans = line
            .spans
            .into_iter()
            .map(|span| span.patch_style(line.style))
            .collect();
        line.style = Default::default();
        let gap = 41usize.saturating_sub(line.width());
        line.spans.push(Span::raw(" ".repeat(gap)));
        if let Some(right) = right.next() {
            let spans = right.spans.into_iter();
            line.spans
                .extend(spans.map(|span| span.patch_style(right.style)));
        }
        lines.push(line);
    }
    let rest = Group::ALL.into_iter().filter(|group| {
        !matches!(
            group,
            Group::Global | Group::Chat | Group::Help | Group::Checks | Group::Settings
        )
    });
    for group in rest {
        let row = |group: Group| {
            let title = title(app, group);
            let title = title
                .spans
                .into_iter()
                .map(move |s| s.patch_style(title.style));
            let keys = keys(app, group).into_iter().flat_map(|key| {
                [
                    Span::styled(format!("  {}", key.label), t.bold(t.text)),
                    Span::styled(format!(" {}", key.short), t.muted()),
                ]
            });
            title.chain(keys).collect::<Vec<_>>()
        };
        let mut spans = row(group);
        // The shorter rows have room for another group.
        let also = match group {
            Group::Models => Some(Group::Help),
            Group::Init => Some(Group::Checks),
            Group::Images => Some(Group::Settings),
            _ => None,
        };
        if let Some(also) = also {
            spans.push(Span::raw("   "));
            spans.extend(row(also));
        }
        lines.push(Line::from(spans));
    }
    lines
}

fn commands(app: &App) -> Vec<Line<'static>> {
    let query = &app.filter.query;
    let commands = COMMANDS
        .iter()
        .filter(|command| holds(query, &[command.name, command.help, command.arguments]));
    let lines = commands.map(|command| {
        let name = format!("{} {}", command.name, command.arguments);
        entry(app, name.trim_end(), command.help, 22)
    });
    lines.collect()
}

fn about(app: &App) -> Vec<Line<'static>> {
    let t = &app.theme;
    let mut lines = vec![
        Line::styled(
            format!("Crustly {}", env!("CARGO_PKG_VERSION")),
            t.bold(t.accent),
        ),
        Line::styled(env!("CARGO_PKG_DESCRIPTION"), t.text()),
        Line::default(),
    ];
    for (name, what) in [
        ("License", env!("CARGO_PKG_LICENSE")),
        ("Source", env!("CARGO_PKG_REPOSITORY")),
        ("Provider", app.provider_name()),
        ("Model", app.provider_model()),
    ] {
        lines.push(entry(app, name, what, 13));
    }
    lines
}

pub(super) fn render_help(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = super::list::filter_line(app);
    let mut focus = 0;
    if !lines.is_empty() {
        // A search looks everywhere.
        let (keys, _) = long_list(app);
        let commands = commands(app);
        let nothing = keys.is_empty() && commands.is_empty();
        lines.extend(keys);
        if !commands.is_empty() {
            let t = &app.theme;
            lines.push(Line::default());
            lines.push(Line::styled("Commands", t.bold(t.accent_soft)));
            lines.extend(commands);
        }
        if nothing {
            lines.push(super::list::nothing(app, ""));
        }
    } else {
        match app.help.page {
            Page::Keys if area.width >= 78 => lines = compact(app),
            Page::Keys => (lines, focus) = long_list(app),
            Page::Commands => {
                lines = commands(app);
                lines.push(Line::default());
                lines.push(Line::styled(
                    "A skill runs with /<its name>.",
                    app.theme.muted(),
                ));
            }
            Page::About => lines = about(app),
        }
    }
    let height = area.height as usize;
    let max = lines.len().saturating_sub(height);
    let top = app.help.scroll.unwrap_or(focus).min(max);
    app.help.shown.set((top, max, height));
    let lines: Vec<_> = lines.into_iter().skip(top).take(height).collect();
    f.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::render::tests::{render_to_string, test_app};

    async fn help(kitty: bool) -> App {
        let mut app = test_app().await;
        app.kitty_keyboard_protocol_active = kitty;
        app.toggle_help().await.unwrap();
        app
    }

    #[tokio::test]
    async fn at_26_the_help_lists_every_key_and_command() {
        for (kitty, width, height) in [
            (false, 80, 24),
            (true, 80, 24),
            (true, 140, 42),
            (true, 60, 200),
        ] {
            let mut app = help(kitty).await;
            let screen = render_to_string(&app, width, height);
            for key in KEYS {
                let listed = screen.contains(&format!("{} ", key.label))
                    && (screen.contains(key.help) || screen.contains(key.short));
                assert_eq!(listed, key.works(kitty), "{key:?}\n{screen}");
            }
            app.help.page = Page::Commands;
            // More of them than rows: the page scrolls.
            let mut screen = String::new();
            for top in (0..COMMANDS.len()).step_by(10) {
                app.help.scroll = Some(top);
                screen.push_str(&render_to_string(&app, width, height));
            }
            app.help.scroll = None;
            for command in COMMANDS {
                assert!(screen.contains(command.name), "{command:?}\n{screen}");
                assert!(screen.contains(command.help), "{command:?}\n{screen}");
            }
        }
    }

    #[tokio::test]
    async fn a_search_looks_in_every_page() {
        let mut app = help(false).await;
        app.filter.query = "memor".to_string();
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("/remember"), "{screen}");
        assert!(screen.contains("x, d, Delete"), "{screen}");
        assert!(!screen.contains("Ctrl+N"), "{screen}");
        app.filter.query = "parsr".to_string();
        let screen = render_to_string(&app, 80, 24);
        assert!(screen.contains("Nothing matches \"parsr\". Esc clears the filter."));
    }

    #[tokio::test]
    async fn help_opens_on_the_keys_of_the_screen() {
        let mut app = test_app().await;
        app.mode = AppMode::Memory;
        app.toggle_help().await.unwrap();
        let screen = render_to_string(&app, 60, 16);
        assert!(screen.contains("Memories"), "{screen}");
        assert!(!screen.contains("Everywhere"), "{screen}");
    }
}

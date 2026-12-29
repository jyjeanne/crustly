//! The `/` and `@` menus above the input (docs/tui-redesign.md §7.4). They
//! follow what is typed and never take a key that types: commands and skills
//! after a `/` that starts the message, paths after an `@`.

use super::app::App;
use super::attachments::is_image_path;
use super::events::{AppMode, TuiEvent};
use super::keymap::{self, COMMANDS};
use super::text::{cut, cut_start, hidden, visible};
use crate::llm::agent::chat_mode::parse_mode_command;
use crate::llm::tools::skill::{list_skills, SkillListing};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Clear,
    Frame,
};
use ratatui_textarea::CursorMove;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Rows at most, title included.
const ROWS: usize = 8;
/// Entries read from the project, and from one directory.
const MOST_FILES: usize = 20_000;
/// Entries offered: nobody scrolls further.
const MOST_OFFERED: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Command,
    Path,
}

/// The word the menu is about, from its `/` or `@` to the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    kind: Kind,
    row: usize,
    /// In characters.
    start: usize,
    /// After the `/`, `@` or `@"`.
    query: String,
    /// Written `@"like this`, for a path with spaces.
    quoted: bool,
}

impl Word {
    fn same_place(&self, other: &Self) -> bool {
        (self.kind, self.row, self.start) == (other.kind, other.row, other.start)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Item {
    /// What takes the place of the word.
    text: String,
    /// Beside the name.
    about: String,
    pub choice: Choice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Choice {
    /// Enter runs it, unless it needs an argument.
    Command {
        argument: Argument,
    },
    /// Where it is.
    File(PathBuf),
    Directory(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Argument {
    None,
    Optional,
    Needed,
}

#[derive(Debug)]
struct Open {
    word: Word,
    items: Vec<Item>,
    selected: usize,
}

/// State of the menus.
#[derive(Debug, Default)]
pub struct Menus {
    open: Option<Open>,
    /// The word whose menu was closed with Esc.
    closed: Option<Word>,
    skills: Vec<SkillListing>,
    /// The paths of the project, as of the last `@`. None: not read yet.
    files: Option<Files>,
    /// The last directory outside the project that was listed.
    listing: Option<(PathBuf, Files)>,
    /// The directory being listed.
    reading: Option<PathBuf>,
}

/// Paths read in the background. A directory ends with `/`.
#[derive(Debug, Clone, Default)]
pub struct Files {
    paths: Vec<String>,
    changed: BTreeSet<String>,
    /// There are more than were read.
    more: bool,
    /// Why there are none.
    error: Option<String>,
}

/// What the background work of a menu found.
#[derive(Debug, Clone)]
pub enum MenuEvent {
    Skills(Vec<SkillListing>),
    Project(Files),
    /// The paths of the project that git says changed.
    Changed(BTreeSet<String>),
    Directory(PathBuf, Files),
}

impl App {
    /// The word at the cursor that has a menu.
    fn menu_word(&self) -> Option<Word> {
        let cursor = self.textarea.cursor();
        let line = self.textarea.lines().get(cursor.0)?;
        let before: Vec<char> = line.chars().take(cursor.1).collect();
        if let Some(start) = open_quote(&before) {
            return Some(Word {
                kind: Kind::Path,
                row: cursor.0,
                start,
                query: before[start + 2..].iter().collect(),
                quoted: true,
            });
        }
        let start = before
            .iter()
            .rposition(|c| c.is_whitespace())
            .map_or(0, |space| space + 1);
        let kind = match before.get(start)? {
            '/' if (cursor.0, start) == (0, 0) => Kind::Command,
            '@' => Kind::Path,
            _ => return None,
        };
        Some(Word {
            kind,
            row: cursor.0,
            start,
            query: before[start + 1..].iter().collect(),
            quoted: false,
        })
    }

    /// The menu on screen. None once the text it was about is gone.
    fn menu(&self) -> Option<&Open> {
        let open = self.menus.open.as_ref()?;
        let chat = self.mode == AppMode::Chat && self.approvals.is_empty();
        let shown = chat && self.confirm.is_none() && !open.items.is_empty();
        (shown && self.menu_word().as_ref() == Some(&open.word)).then_some(open)
    }

    pub(super) fn menu_is_open(&self) -> bool {
        self.menu().is_some()
    }

    /// The keys of an open menu. Whether `event` was one of them.
    pub(super) async fn menu_key(&mut self, event: &KeyEvent) -> Result<bool> {
        if !event.modifiers.is_empty() {
            return Ok(false);
        }
        let Some(menu) = self.menu() else {
            return Ok(false);
        };
        let last = menu.items.len() - 1;
        let item = menu.items[menu.selected.min(last)].clone();
        let Some(menu) = &mut self.menus.open else {
            return Ok(false);
        };
        match event.code {
            KeyCode::Up => menu.selected = menu.selected.checked_sub(1).unwrap_or(last),
            KeyCode::Down => {
                menu.selected = if menu.selected >= last {
                    0
                } else {
                    menu.selected + 1
                }
            }
            KeyCode::Esc => {
                self.menus.closed = Some(menu.word.clone());
                self.menus.open = None;
            }
            KeyCode::Tab => self.complete(&item),
            KeyCode::Enter => return self.choose(item).await,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Put `text` in place of the word.
    fn replace_word(&mut self, text: &str) {
        let Some(open) = self.menus.open.take() else {
            return;
        };
        let mark = if open.word.quoted { 2 } else { 1 };
        let length = open.word.query.chars().count() + mark;
        for _ in 0..length {
            self.textarea.move_cursor(CursorMove::Back);
        }
        self.textarea.delete_str(length);
        self.textarea.insert_str(text);
    }

    fn complete(&mut self, item: &Item) {
        match &item.choice {
            Choice::Command { argument } => {
                let space = match argument {
                    Argument::None => "",
                    _ => " ",
                };
                self.replace_word(&format!("{}{space}", item.text));
                // It would only offer what was just chosen.
                self.menus.closed = self.menu_word();
            }
            Choice::File(_) => self.replace_word(&quoted(&item.text)),
            // What is in it comes next.
            Choice::Directory(_) => {
                // The quote stays open until a file is chosen.
                let spaced = item.text.contains(char::is_whitespace);
                let mark = if spaced { "@\"" } else { "@" };
                self.replace_word(&format!("{mark}{}", item.text));
                self.open_menu();
            }
        }
    }

    /// Enter. `false` when the chat must then send what is in the input.
    async fn choose(&mut self, item: Item) -> Result<bool> {
        match &item.choice {
            Choice::Command {
                argument: Argument::Needed,
            } => self.complete(&item),
            Choice::Command { .. } => {
                self.replace_word(&item.text);
                // Only the command: what follows the cursor is its text.
                return Ok(false);
            }
            Choice::File(path) if is_image_path(path) => {
                self.replace_word("");
                self.attach_file(path.clone()).await?;
            }
            Choice::File(_) | Choice::Directory(_) => self.replace_word(&quoted(&item.text)),
        }
        Ok(true)
    }

    /// Follow what was typed. Only typing opens a menu.
    pub(super) fn follow_menu(&mut self, event: &KeyEvent) {
        let altgr = KeyModifiers::CONTROL | KeyModifiers::ALT;
        let held = event.modifiers.difference(KeyModifiers::SHIFT);
        let typed = match event.code {
            KeyCode::Char(_) => held.is_empty() || held == altgr,
            KeyCode::Backspace | KeyCode::Delete => true,
            _ => false,
        };
        if typed && self.mode == AppMode::Chat && self.approvals.is_empty() {
            self.open_menu();
            return;
        }
        if self.menu().is_none() {
            self.menus.open = None;
        }
    }

    /// After every event: once the text is sent or cleared, the next word is
    /// another one.
    pub(super) fn forget_closed_menu(&mut self) {
        if self.menus.closed.is_some() && self.menu_word().is_none() {
            self.menus.closed = None;
        }
    }

    fn open_menu(&mut self) {
        let Some(word) = self.menu_word() else {
            self.menus.open = None;
            self.menus.closed = None;
            return;
        };
        let place = |known: &Word| known.same_place(&word);
        if self.menus.closed.as_ref().is_some_and(place) {
            return;
        }
        self.menus.closed = None;
        let new = !self.menus.open.as_ref().is_some_and(|m| place(&m.word));
        if new {
            // What is known already is offered at once, then corrected.
            match word.kind {
                Kind::Command => self.read_skills(),
                Kind::Path => self.read_project(),
            }
        }
        if let Some(dir) = self.directory_named(&word) {
            let known = self.menus.listing.as_ref().map(|(dir, _)| dir) == Some(&dir);
            if !known && self.menus.reading.as_ref() != Some(&dir) {
                self.read_directory(dir);
            }
        }
        let items = self.items(&word);
        self.menus.open = Some(Open {
            word,
            items,
            selected: 0,
        });
    }

    /// The choices for `word`, the best first.
    fn items(&self, word: &Word) -> Vec<Item> {
        match word.kind {
            Kind::Command => self.commands(&word.query),
            Kind::Path => match self.directory_named(word) {
                Some(dir) => self.directory_items(word, &dir),
                None => self.project_items(&word.query),
            },
        }
    }

    fn commands(&self, query: &str) -> Vec<Item> {
        let query = query.to_lowercase();
        let commands = COMMANDS.iter().map(|command| Item {
            text: command.name.to_string(),
            about: match command.arguments {
                "" => command.help.to_string(),
                arguments => format!("{arguments}  {}", command.help),
            },
            choice: Choice::Command {
                argument: match command.arguments.chars().next() {
                    None => Argument::None,
                    Some('<') => Argument::Needed,
                    Some(_) => Argument::Optional,
                },
            },
        });
        let skills = self.menus.skills.iter();
        let skills = skills.filter(|skill| !hidden_by_a_command(&skill.name));
        let skills = skills
            .filter(|skill| !hidden(&skill.name))
            .map(|skill| Item {
                text: format!("/{}", skill.name),
                about: skill.description.clone().unwrap_or_default(),
                choice: Choice::Command {
                    argument: Argument::Optional,
                },
            });
        let mut found: Vec<(usize, Item)> = commands
            .chain(skills)
            .filter_map(|item| {
                let name = item.text[1..].to_lowercase();
                let rank = match name.find(&query)? {
                    0 if name == query => 0,
                    0 => 1,
                    _ => 2,
                };
                Some((rank, item))
            })
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        found.into_iter().map(|(_, item)| item).collect()
    }

    fn project_items(&self, query: &str) -> Vec<Item> {
        let Some(files) = &self.menus.files else {
            return Vec::new();
        };
        best(files, query)
            .into_iter()
            .map(|path| self.path_item(path, &self.working_directory.join(path), files))
            .collect()
    }

    fn path_item(&self, text: &str, place: &Path, files: &Files) -> Item {
        let mut about = Vec::new();
        if is_image_path(place) && !text.ends_with('/') {
            about.push("image");
        }
        if files.changed.contains(text) {
            about.push("changed");
        }
        Item {
            text: text.to_string(),
            about: about.join(", "),
            choice: match text.ends_with('/') {
                true => Choice::Directory(place.to_path_buf()),
                false => Choice::File(place.to_path_buf()),
            },
        }
    }

    /// The directory `@../`, `@~/` or `@/` names, up to its last `/`.
    fn directory_named(&self, word: &Word) -> Option<PathBuf> {
        if word.kind != Kind::Path {
            return None;
        }
        let (dir, _) = word.query.rsplit_once('/')?;
        if let Some(rest) = word.query.strip_prefix("~/") {
            let inside = rest.rsplit_once('/').map_or("", |(inside, _)| inside);
            return Some(dirs::home_dir()?.join(inside));
        }
        let elsewhere = word.query.starts_with("../")
            || word.query.starts_with('/')
            // `C:/`, on Windows.
            || Path::new(&word.query).is_absolute();
        elsewhere.then(|| self.working_directory.join(format!("{dir}/")))
    }

    fn directory_items(&self, word: &Word, dir: &Path) -> Vec<Item> {
        let Some((_, files)) = self.menus.listing.as_ref().filter(|(d, _)| d == dir) else {
            return Vec::new();
        };
        let (typed, name) = word.query.rsplit_once('/').unwrap_or_default();
        let found = best(files, name).into_iter();
        let items = found.map(|entry| {
            let mut item = self.path_item(entry, &dir.join(entry), files);
            item.text = format!("{typed}/{entry}");
            item
        });
        items.collect()
    }

    fn read_skills(&self) {
        let directory = self.working_directory.clone();
        self.read(move || MenuEvent::Skills(list_skills(&directory)));
    }

    fn read_project(&self) {
        let directory = self.working_directory.clone();
        let changed = directory.clone();
        self.read(move || MenuEvent::Project(project_files(&directory)));
        self.read(move || MenuEvent::Changed(changed_files(&changed)));
    }

    fn read_directory(&mut self, directory: PathBuf) {
        self.menus.reading = Some(directory.clone());
        self.read(move || {
            let files = directory_files(&directory);
            MenuEvent::Directory(directory, files)
        });
    }

    fn read(&self, work: impl FnOnce() -> MenuEvent + Send + 'static) {
        let sender = self.event_sender();
        tokio::task::spawn_blocking(move || {
            let _ = sender.send(TuiEvent::Menu(work()));
        });
    }

    pub(super) fn menu_event(&mut self, event: MenuEvent) {
        let menus = &mut self.menus;
        match event {
            MenuEvent::Skills(skills) => menus.skills = skills,
            MenuEvent::Project(mut files) => {
                files.changed = menus.files.take().unwrap_or_default().changed;
                menus.files = Some(files);
            }
            MenuEvent::Changed(changed) => {
                menus.files.get_or_insert_default().changed = changed;
            }
            MenuEvent::Directory(directory, files) => {
                if menus.reading.as_ref() == Some(&directory) {
                    menus.reading = None;
                    menus.listing = Some((directory, files));
                }
            }
        }
        // The choice stays on the same item.
        let Some(open) = self.menus.open.take() else {
            return;
        };
        let items = self.items(&open.word);
        let chosen = open.items.get(open.selected).filter(|_| open.selected > 0);
        let selected = items
            .iter()
            .position(|item| Some(&item.text) == chosen.map(|chosen| &chosen.text));
        self.menus.open = Some(Open {
            selected: selected.unwrap_or(0),
            items,
            ..open
        });
    }

    /// What to say above the choices, if anything.
    fn menu_title(&self, menu: &Open) -> Option<String> {
        if menu.word.kind != Kind::Path {
            return None;
        }
        let directory = self.directory_named(&menu.word);
        let files = match &directory {
            Some(_) => self.menus.listing.as_ref().map(|(_, files)| files),
            None => self.menus.files.as_ref(),
        }?;
        files.more.then(|| {
            let what = if directory.is_some() {
                "names"
            } else {
                "files"
            };
            format!("first 20,000 {what}")
        })
    }
}

/// Whether typing `/name` runs a command of the interface, not this skill.
pub(super) fn hidden_by_a_command(name: &str) -> bool {
    let typed = format!("/{name}");
    keymap::find_command(&typed).is_some() || parse_mode_command(&typed).is_some()
}

/// Where a path written `@"like this`, not closed yet, starts.
fn open_quote(before: &[char]) -> Option<usize> {
    let quote = before.iter().rposition(|c| *c == '"')?;
    let start = quote.checked_sub(1).filter(|at| before[*at] == '@')?;
    let begins = start == 0 || before[start - 1].is_whitespace();
    begins.then_some(start)
}

/// `path` as it goes into a message.
fn quoted(path: &str) -> String {
    if path.contains(char::is_whitespace) {
        format!("\"{path}\"")
    } else {
        path.to_string()
    }
}

/// The paths that match `query`, the best first: the name before the rest of
/// the path, whole before in pieces, changed files before the others.
fn best<'a>(files: &'a Files, query: &str) -> Vec<&'a str> {
    let query = query.to_lowercase();
    let mut found: Vec<_> = files
        .paths
        .iter()
        .filter_map(|path| {
            let rank = rank(&path.to_lowercase(), &query)?;
            let unchanged = !files.changed.contains(path);
            Some((rank, unchanged, path.len(), path.as_str()))
        })
        .collect();
    if query.is_empty() {
        // In the order of the tree.
        found.sort_unstable_by_key(|(_, unchanged, _, path)| (*unchanged, *path));
    } else {
        found.sort_unstable();
    }
    found.truncate(MOST_OFFERED);
    found.into_iter().map(|(.., path)| path).collect()
}

fn rank(path: &str, query: &str) -> Option<u8> {
    let name = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path);
    if name.starts_with(query) {
        return Some(0);
    }
    if name.contains(query) {
        return Some(1);
    }
    if path.contains(query) {
        return Some(2);
    }
    let mut left = path.chars();
    let in_pieces = query.chars().all(|c| left.any(|p| p == c));
    in_pieces.then_some(3)
}

/// A name that can be shown and typed as it is.
fn usable(path: &Path) -> Option<String> {
    let path = path.to_str().filter(|path| !hidden(path))?;
    Some(if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_string()
    })
}

/// The paths under `root` that git does not ignore.
fn project_files(root: &Path) -> Files {
    let mut files = Files::default();
    let walk = ignore::WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();
    for entry in walk.flatten().skip(1) {
        if files.paths.len() == MOST_FILES {
            files.more = true;
            break;
        }
        let relative = entry.path().strip_prefix(root).ok().and_then(usable);
        if let Some(mut path) = relative {
            if entry.file_type().is_some_and(|kind| kind.is_dir()) {
                path.push('/');
            }
            files.paths.push(path);
        }
    }
    files
}

/// The paths of the repository around `root` that changed since the last
/// commit, from `root`.
fn changed_files(root: &Path) -> BTreeSet<String> {
    let find = || -> Result<BTreeSet<String>, git2::Error> {
        let repository = git2::Repository::discover(root)?;
        let mut options = git2::StatusOptions::new();
        options
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .update_index(false);
        let statuses = repository.statuses(Some(&mut options))?;
        let top = repository.workdir().map(|top| top.canonicalize());
        let (Some(Ok(top)), Ok(root)) = (top, root.canonicalize()) else {
            return Ok(BTreeSet::new());
        };
        let changed = statuses.iter().filter_map(|status| {
            // Piece by piece: `/` does not separate in a canonical path on
            // Windows.
            let mut path = top.clone();
            path.extend(status.path().ok()?.split('/'));
            usable(path.strip_prefix(&root).ok()?)
        });
        Ok(changed.collect())
    };
    find().unwrap_or_default()
}

/// What is in `directory`, the directories first.
fn directory_files(directory: &Path) -> Files {
    let mut files = Files::default();
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(e) => {
            files.error = Some(e.to_string());
            return files;
        }
    };
    for entry in entries.flatten() {
        if files.paths.len() == MOST_FILES {
            files.more = true;
            break;
        }
        if let Some(mut name) = usable(Path::new(&entry.file_name())) {
            if entry.path().is_dir() {
                name.push('/');
            }
            files.paths.push(name);
        }
    }
    files
}

/// Draw the menu over what is above `dock`.
pub(super) fn render_menu(f: &mut Frame, app: &App, above: Rect, dock: Rect) {
    let Some(menu) = app.menu() else {
        return;
    };
    let t = &app.theme;
    let title = app.menu_title(menu);
    let most = ROWS.min((dock.y - above.y).into()) - usize::from(title.is_some());
    let shown = menu.items.len().min(most);
    let selected = menu.selected.min(menu.items.len() - 1);
    let first = (selected + 1).saturating_sub(shown);
    let width = usize::from(dock.width.saturating_sub(3));

    let mut lines = Vec::new();
    if let Some(title) = title {
        lines.push(Line::styled(format!("  {title}"), t.muted()));
    }
    for (index, item) in menu.items.iter().enumerate().skip(first).take(shown) {
        let mark = if index == selected { "▌ " } else { "  " };
        let name = match item.choice {
            Choice::Command { .. } => cut(&format!("{:<14}", item.text), width),
            // Its end says the most.
            _ => cut_start(&item.text, width),
        };
        let room = width.saturating_sub(name.chars().count() + 2);
        let about = match room {
            0..=7 => String::new(),
            _ => cut(&visible(&item.about), room),
        };
        lines.push(Line::from(vec![
            Span::styled(mark, t.fg(t.accent)),
            Span::styled(name, t.text()),
            Span::styled(format!("  {about}"), t.muted()),
        ]));
    }
    let area = Rect {
        y: dock.y - lines.len() as u16,
        height: lines.len() as u16,
        ..dock
    };
    f.render_widget(Clear, area);
    let buffer = f.buffer_mut();
    buffer.set_style(area, ratatui::style::Style::new().bg(t.surface));
    let title_rows = lines.len() - shown;
    for (row, (y, line)) in (area.y..area.bottom()).zip(&lines).enumerate() {
        buffer.set_line(area.x, y, line, area.width);
        if row >= title_rows && first + row - title_rows == selected {
            let row = Rect {
                y,
                height: 1,
                ..area
            };
            buffer.set_style(row, t.chosen());
        }
    }
}

#[cfg(test)]
mod tests;

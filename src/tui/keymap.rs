//! The single table of keys and commands (docs/tui-redesign.md §7.3, §10).
//!
//! A key's label is its definition: [`Key::pressed`] reads it. The handlers,
//! the status bar and the help use the same entries, so a key cannot work
//! without being listed, nor be listed under another name.

use super::events::AppMode;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Where a key works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Global,
    Chat,
    Permission,
    List,
    Sessions,
    Review,
    Git,
    Checks,
    Images,
    Memories,
    Models,
    Mcp,
    Init,
    Settings,
    Help,
}

impl Group {
    pub const ALL: [Self; 15] = [
        Self::Global,
        Self::Chat,
        Self::Permission,
        Self::List,
        Self::Sessions,
        Self::Review,
        Self::Git,
        Self::Checks,
        Self::Images,
        Self::Memories,
        Self::Models,
        Self::Mcp,
        Self::Init,
        Self::Settings,
        Self::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Global => "Everywhere",
            Self::Chat => "Chat",
            Self::Permission => "Permission",
            Self::List => "Lists",
            Self::Sessions => "Sessions",
            Self::Review => "Review",
            Self::Git => "/git",
            Self::Checks => "/verify",
            Self::Images => "/attach",
            Self::Memories => "Memories",
            Self::Models => "Models",
            Self::Mcp => "/mcp",
            Self::Init => "/init",
            Self::Settings => "/settings",
            Self::Help => "Help",
        }
    }

    /// The group of a screen that has keys of its own.
    pub fn of(mode: AppMode) -> Option<Self> {
        match mode {
            AppMode::Sessions => Some(Self::Sessions),
            AppMode::Plan | AppMode::Proposal => Some(Self::Review),
            AppMode::GitReview => Some(Self::Git),
            AppMode::Verify => Some(Self::Checks),
            AppMode::Attachments => Some(Self::Images),
            AppMode::Memory => Some(Self::Memories),
            AppMode::Models => Some(Self::Models),
            AppMode::Mcp => Some(Self::Mcp),
            AppMode::ProjectInit => Some(Self::Init),
            AppMode::Settings => Some(Self::Settings),
            AppMode::Skills => Some(Self::List),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub group: Group,
    /// The key, or several that do the same, as the user reads them.
    pub label: &'static str,
    /// What it does, in a word or two for the status bar.
    pub short: &'static str,
    pub help: &'static str,
    /// Only terminals with the Kitty protocol tell it from another key.
    pub kitty: bool,
}

const fn key(group: Group, label: &'static str, short: &'static str, help: &'static str) -> Key {
    Key {
        group,
        label,
        short,
        help,
        kitty: false,
    }
}

const fn kitty(key: Key) -> Key {
    Key { kitty: true, ..key }
}

macro_rules! keys {
    ($($name:ident = $key:expr;)*) => {
        $(pub const $name: Key = $key;)*
        /// Every key there is.
        pub const KEYS: &[Key] = &[$($name),*];
    };
}

use Group::*;

keys! {
    HELP = key(Global, "F1", "help", "Help");
    CTRL_H = key(Global, "Ctrl+H", "help", "Help, or delete a word");
    MODE = key(Global, "Shift+Tab", "mode", "Change what asks");
    QUIT = key(Global, "Ctrl+C", "quit", "Stop, clear; twice: quit");
    NEW_SESSION = key(Global, "Ctrl+N", "new", "New session, sessions");
    SESSIONS = key(Global, "Ctrl+L", "sessions", "New session, sessions");

    SEND = key(Chat, "Enter", "send", "Send");
    SEND_KITTY = kitty(key(Chat, "Ctrl+Enter", "send", "Send"));
    NEWLINE_KITTY = kitty(key(Chat, "Shift+Enter", "newline", "New line"));
    NEWLINE = key(Chat, "Alt+Enter, Ctrl+J", "newline", "New line");
    ATTACH = key(Chat, "@", "files", "Attach an image or a path");
    HISTORY = key(Chat, "↑, ↓", "history", "Earlier messages");
    UNDO = key(Chat, "Ctrl+Z", "undo", "Undo, redo");
    REDO = key(Chat, "Alt+Z, Ctrl+Shift+Z", "redo", "Undo, redo");
    WORD = key(Chat, "Ctrl+←, Ctrl+→", "word", "Move by word");
    COPY = key(Chat, "Ctrl+Y", "copy", "Copy the answer or code");
    PASTE = key(Chat, "Ctrl+V", "paste", "Paste text or an image");
    PAGE = key(Chat, "PgUp, PgDn", "scroll", "Scroll, newest");
    LATEST = key(Chat, "Ctrl+End", "latest", "Scroll, newest");
    THINKING = key(Chat, "Alt+T", "thinking", "Unfold the thinking");
    DRAWER = key(Chat, "Ctrl+T, Tab", "details", "Context and session");
    PLAN = key(Chat, "Ctrl+P", "plan", "Plan or proposal");
    MODEL_INFO = key(Chat, "Ctrl+O", "model", "Model info");
    OLLAMA = key(Chat, "Ctrl+W", "Ollama", "Local models");
    GGUF = key(Chat, "Ctrl+G", ".gguf", "Local models");
    PULL = key(Chat, "Ctrl+D", "download", "Download a model");
    CLEAR = key(Chat, "Ctrl+K", "clear", "Twice: clear the session");
    INTERRUPT = key(Chat, "Esc", "interrupt", "Stop the answer, clear");

    ALLOW = key(Permission, "y, a", "allow", "Allow once");
    DENY = key(Permission, "n, d, Esc", "deny", "Deny");
    DETAILS = key(Permission, "v", "details", "Everything it asks for");
    RAW = key(Permission, "j", "JSON", "In the details: raw JSON");
    STOP_REVISE = key(Permission, "r", "revise", "Stop and revise the proposal");

    MOVE = key(List, "↑, ↓, PgUp, PgDn, Home, End", "move", "Move");
    OPEN = key(List, "Enter", "open", "Main action");
    FILTER = key(List, "/", "filter", "Filter");
    BACK = key(List, "Esc", "back", "Back");

    ADD = key(Sessions, "n", "new", "New");
    RENAME = key(Sessions, "e", "rename", "Rename");
    REMOVE = key(Sessions, "x, Delete", "archive", "Archive or delete");
    ARCHIVES = key(Sessions, "v", "archives", "Archives");
    RESTORE = key(Sessions, "u", "restore", "Restore");

    APPROVE = key(Review, "y, Ctrl+A", "approve", "Approve");
    REJECT = key(Review, "n, Ctrl+R", "reject", "Reject");
    // Without the Kitty protocol Ctrl+I arrives as Tab.
    CHANGE = key(Review, "e, Ctrl+I, Tab", "change", "Ask for changes");
    GO_ON = key(Review, "g", "go on", "Go on with changed files");

    SELECT_FILE = key(Git, "Space", "select", "Select a file or not");
    SHOW_DIFF = key(Git, "d", "diff", "Show the diff");
    EDIT_MESSAGE = key(Git, "e", "edit", "Edit the commit message");
    OTHER_MESSAGE = key(Git, "r", "another", "Another message");
    CONFIRM_COMMIT = key(Git, "y", "commit", "Commit a breaking change");
    UNDO_PART = key(Git, "p", "in part", "Undo the selected files only");

    RUN_ONCE = key(Checks, "y", "once", "Run once, or write the file");
    TRUST = key(Checks, "t", "trust", "Trust in this project");
    NOT_NOW = key(Checks, "n", "no", "Not now");

    REMOVE_IMAGE = key(Images, "x, Delete", "remove", "Remove an attached image");

    ACCEPT = key(Memories, "a", "approve", "Approve");
    REFUSE = key(Memories, "r", "reject", "Reject");
    SCOPE = key(Memories, "f", "scope", "Scope");
    CATEGORY = key(Memories, "c", "category", "Category");
    REMEMBER = key(Memories, "n", "add", "Add");
    FORGET = key(Memories, "x, d, Delete", "forget", "Forget");

    REFRESH = key(Models, "r, Ctrl+R", "refresh", "Refresh");
    DOWNLOAD = key(Models, "n", "download", "Download by name or URL");
    REMOVE_MODEL = key(Models, "x, Delete", "delete", "Delete, or stop a download");
    ENGINE = key(Models, "Tab, ←, →", "tab", "Ollama or llama.cpp");

    RECONNECT = key(Mcp, "r", "reconnect", "Connect again");
    COPY_ERROR = key(Mcp, "y", "copy", "Copy the error");

    TOGGLE = key(Init, "Space", "accept", "Accept or decline");
    EDIT = key(Init, "e", "edit", "Edit or answer");
    WRITE = key(Init, "w", "write", "Write the files");

    VALUE = key(Settings, "←, →", "change", "Change and save");
    DEFAULT = key(Settings, "r", "default", "Back to the default");

    TABS = key(Help, "Tab, ←, →", "page", "Change page");
}

impl Key {
    /// Whether `event` is this key, or one of these keys.
    pub fn pressed(&self, event: &KeyEvent) -> bool {
        self.label
            .split(", ")
            .any(|chord| parse(chord).is_some_and(|(code, mods)| matches(event, code, mods)))
    }

    /// Whether it can be announced: some terminals send it as another key.
    pub fn works(&self, kitty: bool) -> bool {
        kitty || !self.kitty
    }

    /// The first of its keys.
    pub fn first(&self) -> &'static str {
        self.label.split(", ").next().unwrap_or(self.label)
    }
}

fn parse(chord: &str) -> Option<(KeyCode, KeyModifiers)> {
    let mut modifiers = KeyModifiers::NONE;
    let mut name = chord;
    while let Some((modifier, rest)) = name.split_once('+').filter(|(_, rest)| !rest.is_empty()) {
        modifiers |= match modifier {
            "Ctrl" => KeyModifiers::CONTROL,
            "Alt" => KeyModifiers::ALT,
            "Shift" => KeyModifiers::SHIFT,
            _ => return None,
        };
        name = rest;
    }
    let mut chars = name.chars();
    let code = match name {
        "Tab" if modifiers == KeyModifiers::SHIFT => KeyCode::BackTab,
        "Tab" => KeyCode::Tab,
        "Enter" => KeyCode::Enter,
        "Esc" => KeyCode::Esc,
        "Space" => KeyCode::Char(' '),
        "Delete" => KeyCode::Delete,
        "PgUp" => KeyCode::PageUp,
        "PgDn" => KeyCode::PageDown,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "F1" => KeyCode::F(1),
        "↑" => KeyCode::Up,
        "↓" => KeyCode::Down,
        "←" => KeyCode::Left,
        "→" => KeyCode::Right,
        _ => match (chars.next(), chars.next()) {
            (Some(c), None) => KeyCode::Char(c.to_ascii_lowercase()),
            _ => return None,
        },
    };
    Some((code, modifiers))
}

fn matches(event: &KeyEvent, code: KeyCode, modifiers: KeyModifiers) -> bool {
    let held = event.modifiers;
    match (event.code, code) {
        // Its Shift is part of the code.
        (KeyCode::BackTab, KeyCode::BackTab) => true,
        (KeyCode::Char(typed), KeyCode::Char(c)) if typed.eq_ignore_ascii_case(&c) => {
            // A letter alone is the same in capitals.
            let ignored = if modifiers.is_empty() {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::NONE
            };
            held.difference(ignored) == modifiers
        }
        // Whatever is held with them, they mean nothing else.
        (KeyCode::Esc | KeyCode::F(1) | KeyCode::PageUp | KeyCode::PageDown, code) => {
            event.code == code
        }
        (typed, code) => typed == code && held == modifiers,
    }
}

/// What a `/` command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Help,
    Sessions,
    Plan,
    Ask,
    Code,
    Mode,
    Architect,
    Attach,
    Detach,
    Paste,
    VisualDebug,
    Git,
    Verify,
    Init,
    Map,
    Model,
    Info,
    Remember,
    Memories,
    Memory,
    Forget,
    Skills,
    Mcp,
    Thinking,
    Settings,
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub name: &'static str,
    pub arguments: &'static str,
    pub help: &'static str,
    pub action: Action,
}

const fn command(
    name: &'static str,
    arguments: &'static str,
    help: &'static str,
    action: Action,
) -> Command {
    Command {
        name,
        arguments,
        help,
        action,
    }
}

/// Every command of the interface. A skill of the same name is hidden.
pub const COMMANDS: &[Command] = &[
    command("/help", "", "This help", Action::Help),
    command(
        "/sessions",
        "",
        "Open, rename or archive a session",
        Action::Sessions,
    ),
    command(
        "/plan",
        "",
        "The plan or proposal under review",
        Action::Plan,
    ),
    command(
        "/ask",
        "[question]",
        "Answer without changing anything",
        Action::Ask,
    ),
    command(
        "/code",
        "[change]",
        "Make changes, with your approvals",
        Action::Code,
    ),
    command("/mode", "[reset]", "Ask or Code, and why", Action::Mode),
    command(
        "/architect",
        "[request]",
        "Design a change, then apply it",
        Action::Architect,
    ),
    command(
        "/attach",
        "[images]",
        "Attach images; alone, list them",
        Action::Attach,
    ),
    command(
        "/detach",
        "[n|all]",
        "Remove an attached image",
        Action::Detach,
    ),
    command("/paste", "", "Attach the clipboard's image", Action::Paste),
    command(
        "/visual-debug",
        "[mode]",
        "Find what is wrong on a screenshot",
        Action::VisualDebug,
    ),
    command(
        "/git",
        "[command]",
        "See, undo or commit Crustly's work",
        Action::Git,
    ),
    command(
        "/verify",
        "[command]",
        "Run, fix or trust the checks",
        Action::Verify,
    ),
    command(
        "/init",
        "[options]",
        "Write a project guide to AGENTS.md",
        Action::Init,
    ),
    command("/map", "[focus]", "Outline of the repository", Action::Map),
    command("/model", "", "Switch to another model", Action::Model),
    command("/info", "", "Model, context, last answer", Action::Info),
    command("/remember", "<text>", "Save a memory", Action::Remember),
    command(
        "/memories",
        "",
        "Browse and review memories",
        Action::Memories,
    ),
    command(
        "/memory",
        "",
        "State of the long-term memory",
        Action::Memory,
    ),
    command("/forget", "<text>", "Forget a memory", Action::Forget),
    command("/skills", "", "Skills; /<name> runs one", Action::Skills),
    command("/mcp", "", "MCP servers", Action::Mcp),
    command(
        "/thinking",
        "",
        "Unfold the last thinking",
        Action::Thinking,
    ),
    command(
        "/settings",
        "",
        "Interface, agent, API keys",
        Action::Settings,
    ),
    command("/clear", "", "Clear the session's messages", Action::Clear),
];

pub fn find_command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn every_label_is_a_key() {
        for key in KEYS {
            for chord in key.label.split(", ") {
                let (code, modifiers) = parse(chord).expect(chord);
                assert!(key.pressed(&event(code, modifiers)), "{chord}");
            }
        }
    }

    #[test]
    fn a_key_means_one_thing_on_a_screen() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                let together = a.group == b.group
                    || a.group == Global
                    || (a.group == List && b.group != Permission);
                for chord in b.label.split(", ").filter(|_| together) {
                    let (code, modifiers) = parse(chord).unwrap();
                    assert!(
                        !a.pressed(&event(code, modifiers)),
                        "{chord}: {} and {}",
                        a.help,
                        b.help
                    );
                }
            }
        }
    }

    #[test]
    fn a_modifier_makes_another_key() {
        let press = |key: Key, c, modifiers| key.pressed(&event(KeyCode::Char(c), modifiers));
        let (ctrl, shift) = (KeyModifiers::CONTROL, KeyModifiers::SHIFT);
        assert!(press(APPROVE, 'y', KeyModifiers::NONE));
        assert!(press(APPROVE, 'Y', shift));
        assert!(!press(APPROVE, 'y', ctrl));
        assert!(press(APPROVE, 'a', ctrl));
        assert!(!press(APPROVE, 'a', KeyModifiers::NONE));
        assert!(press(UNDO, 'z', ctrl) && !press(UNDO, 'Z', ctrl | shift));
        assert!(press(REDO, 'Z', ctrl | shift) && !press(REDO, 'z', ctrl));
        assert!(MODE.pressed(&event(KeyCode::BackTab, shift)));
        assert!(MODE.pressed(&event(KeyCode::BackTab, KeyModifiers::NONE)));
        assert!(!DRAWER.pressed(&event(KeyCode::BackTab, shift)));
    }

    #[test]
    fn a_command_is_listed_once() {
        for command in COMMANDS {
            assert_eq!(find_command(command.name), Some(command));
        }
    }
}

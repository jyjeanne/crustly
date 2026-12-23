//! Ask and Code in the TUI (docs/ask-code-modes.md): the commands that
//! choose the mode, and what is shown of it. What a mode allows is decided
//! where the tools run, not here.

use super::app::App;
use crate::llm::agent::chat_mode::{parse_mode_command, ChatMode, ModeCommand, MODE_USAGE};
use anyhow::Result;

/// The slash commands of `App::try_handle_slash_command` other than the mode
/// commands. They cannot follow `/ask` or `/code`.
const BUILT_IN_COMMANDS: &[&str] = &[
    "/skills",
    "/init",
    "/architect",
    "/git",
    "/verify",
    "/map",
    "/attach",
    "/detach",
    "/paste",
    "/visual-debug",
    "/remember",
    "/forget",
    "/memories",
    "/memory",
    "/mcp",
    "/help",
];

/// What the request in flight runs as, for the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestMode {
    pub mode: ChatMode,
    pub why: ModeReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeReason {
    /// The session's mode when the message was sent.
    Session,
    /// `/ask <text>` or `/code <text>`.
    ThisMessage,
    /// A task of an approved plan.
    Plan,
    /// The editor, on an approved proposal.
    Proposal,
}

impl RequestMode {
    pub fn session(mode: ChatMode) -> Self {
        Self {
            mode,
            why: ModeReason::Session,
        }
    }

    /// `ASK`, `CODE, this message`, `CODE, plan`.
    pub fn label(self) -> String {
        let mode = self.mode.as_str().to_uppercase();
        match self.why {
            ModeReason::Session => mode,
            ModeReason::ThisMessage => format!("{mode}, this message"),
            ModeReason::Plan => format!("{mode}, plan"),
            ModeReason::Proposal => format!("{mode}, proposal"),
        }
    }
}

impl App {
    /// The mode the next plain message runs in.
    pub fn session_mode(&self) -> ChatMode {
        self.stored_mode().unwrap_or(self.config.agent.default_mode)
    }

    fn stored_mode(&self) -> Option<ChatMode> {
        let session = self.current_session.as_ref()?;
        ChatMode::from_stored(session.chat_mode.as_deref())
    }

    /// What the status bar shows: the request in flight, else the session.
    pub fn shown_mode(&self) -> RequestMode {
        if self.executing_plan {
            return RequestMode {
                mode: ChatMode::Code,
                why: ModeReason::Plan,
            };
        }
        self.request_mode
            .filter(|_| self.is_processing)
            .unwrap_or_else(|| RequestMode::session(self.session_mode()))
    }

    /// `--mode`: the session on screen starts in `mode`, as if the user had
    /// typed `/chat-mode`.
    pub fn set_start_mode(&mut self, mode: Option<ChatMode>) {
        self.start_mode = mode;
    }

    pub(super) async fn apply_start_mode(&mut self) {
        if let Some(mode) = self.start_mode.take() {
            self.change_mode(Some(mode)).await;
        }
    }

    /// A stored mode this version does not know is read as Ask: say so once,
    /// when the session opens.
    pub(super) fn check_stored_mode(&mut self) {
        let Some(session) = &mut self.current_session else {
            return;
        };
        let Some(stored) = session.chat_mode.as_deref() else {
            return;
        };
        if stored.parse::<ChatMode>().is_ok() {
            return;
        }
        let text = format!(
            "⚠️ This session was saved in a mode this version does not know ('{}'). It opens in \
             Ask, which is read-only; `/code` switches to Code.",
            stored.chars().take(40).collect::<String>()
        );
        session.chat_mode = Some(ChatMode::Ask.as_str().to_string());
        self.say(text);
    }

    /// Handle `/ask`, `/code`, `/mode` and `/chat-mode`. `false` when `line`
    /// is none of them.
    pub(super) async fn mode_command(&mut self, line: &str) -> Result<bool> {
        let Some(command) = parse_mode_command(line) else {
            return Ok(false);
        };
        match command {
            ModeCommand::Switch(mode) => {
                self.change_mode(Some(mode)).await;
                self.refresh_idle_context_usage();
            }
            ModeCommand::Reset => {
                self.change_mode(None).await;
                self.refresh_idle_context_usage();
            }
            ModeCommand::Show => {
                let text = self.describe_mode();
                self.say(text);
            }
            ModeCommand::Usage => self.say(MODE_USAGE),
            ModeCommand::Once(mode, message) => {
                let first = message.split_whitespace().next().unwrap_or(message);
                if BUILT_IN_COMMANDS.contains(&first) || parse_mode_command(message).is_some() {
                    self.say(MODE_USAGE);
                    return Ok(true);
                }
                let content = match self.skill_message(message).await? {
                    Some(prompt) => prompt,
                    None => message.to_string(),
                };
                let request = self.request_in(mode);
                self.send_typed_in(line.to_string(), content, request)
                    .await?;
            }
        }
        Ok(true)
    }

    /// One message in `mode`, whatever the session's.
    pub(super) fn request_in(&self, mode: ChatMode) -> RequestMode {
        RequestMode {
            mode,
            why: if mode == self.session_mode() {
                ModeReason::Session
            } else {
                ModeReason::ThisMessage
            },
        }
    }

    /// Change the session's mode; `None` follows the configured default. The
    /// request in flight, if any, keeps the mode it was sent with.
    async fn change_mode(&mut self, mode: Option<ChatMode>) {
        let stored = mode.map(ChatMode::as_str);
        let Some(session) = &mut self.current_session else {
            return;
        };
        session.chat_mode = stored.map(String::from);
        let id = session.id;
        let saved = self.session_service.set_chat_mode(id, stored).await;

        let now = match self.session_mode() {
            ChatMode::Ask => "Ask mode: read-only",
            ChatMode::Code => "Code mode",
        };
        if let Err(e) = saved {
            tracing::error!("Could not save the mode of session {id}: {e:#}");
            self.error_message = Some(format!(
                "{now}, but it could not be saved: the session will not remember it ({e})"
            ));
        } else if self.is_processing {
            self.notify(format!(
                "{now} from the next message; the current request is unchanged"
            ));
        } else {
            self.notify(now);
        }
    }

    fn describe_mode(&self) -> String {
        let what = match self.session_mode() {
            ChatMode::Ask => {
                "Ask: read-only. It investigates and answers; it cannot edit files, run \
                              commands or use the network."
            }
            ChatMode::Code => "Code: it can edit files and run commands, with your approvals.",
        };
        let from = if self.stored_mode().is_some() {
            "chosen for this session; `/mode reset` returns to the configured default"
        } else {
            "the default, from `[agent] default_mode`"
        };
        let mut text = format!("{what}\n\nWhere it comes from: {from}.");
        let shown = self.shown_mode();
        if self.is_processing && shown.mode != self.session_mode() {
            text.push_str(&format!(
                "\n\nThe current request runs as [{}].",
                shown.label()
            ));
        }
        text
    }

    /// The message to send when `line` is `/<skill> [arguments]`.
    pub(super) async fn skill_message(&self, line: &str) -> Result<Option<String>> {
        let line = line.trim();
        if !line.starts_with('/') {
            return Ok(None);
        }
        let command = line.split_whitespace().next().unwrap_or(line);
        // Resolution walks every ancestor directory of cwd (plus the user's
        // home) doing blocking filesystem I/O - the same lookup SkillTool
        // wraps in spawn_blocking. Run it off this task too: this fallback
        // fires on every submitted "/word", and the TUI's draw/handle-key
        // loop is sequential, so blocking here would stall rendering on a
        // deep cwd or a slow/network-mounted HOME.
        let name = command.trim_start_matches('/').to_string();
        let cwd = self.working_directory.clone();
        let resolved = tokio::task::spawn_blocking(move || {
            crate::llm::tools::skill::resolve_skill_content(&name, &cwd)
        })
        .await
        .map_err(|e| anyhow::anyhow!("skill lookup task panicked: {e}"))?;
        let args = line[command.len()..].trim();
        Ok(resolved.map(|(prompt, _description)| {
            if args.is_empty() {
                prompt
            } else {
                format!("{prompt}\n\nAdditional arguments: {args}")
            }
        }))
    }
}

#[cfg(test)]
mod tests;

//! The Settings screen (docs/tui-redesign.md §7.14): what can be changed, what
//! the user's configuration file becomes, and where the API keys come from.
//! It sends no request and reads no keyring: everything was found at startup.

use super::app::App;
use super::events::AppMode;
use super::keymap;
use super::lists::{moved, Confirm, Confirmed};
use super::theme::Theme;
use crate::config::credentials::{builtin_specs, KeySpec};
use crate::config::{ui, Config, KeySource, PlanExecMode, ToolProfile, UiTheme};
use crate::llm::provider::openai_compatible::{endpoint_is_local, key_spec};
use crate::llm::provider::ErrorCategory;
use anyhow::{Context, Result};
use crossterm::event::{KeyCode, KeyEvent};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// A key of the configuration that can be changed here.
pub(super) struct Setting {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    /// Each value as the file has it, and as it is shown.
    values: &'static [(&'static str, &'static str)],
    /// Whether it needs a restart.
    pub next_start: bool,
    pub what: &'static str,
    /// Which of `values` a configuration has.
    read: fn(&Config) -> usize,
}

const OFF_ON: &[(&str, &str)] = &[("false", "off"), ("true", "on")];

pub(super) const SETTINGS: [Setting; 7] = [
    Setting {
        section: "ui",
        key: "theme",
        label: "Theme",
        values: &[
            ("dark", "dark"),
            ("light", "light"),
            ("terminal", "terminal"),
        ],
        next_start: false,
        what: "terminal: its own background and 16 colours. NO_COLOR removes every colour.",
        read: |config| match config.ui.theme {
            UiTheme::Dark => 0,
            UiTheme::Light => 1,
            UiTheme::Terminal => 2,
        },
    },
    Setting {
        section: "ui",
        key: "mouse",
        label: "Mouse wheel",
        values: OFF_ON,
        next_start: false,
        what: "The wheel scrolls. Most terminals then select text only with Shift held.",
        read: |config| config.ui.mouse.into(),
    },
    Setting {
        section: "ui",
        key: "animations",
        label: "Animations",
        values: OFF_ON,
        next_start: false,
        what: "Ferris and the spinner move.",
        read: |config| config.ui.animations.into(),
    },
    Setting {
        section: "ui",
        key: "ascii",
        label: "ASCII symbols",
        values: OFF_ON,
        next_start: false,
        what: "Borders and symbols in ASCII. Messages and files are shown as they are.",
        read: |config| config.ui.ascii.into(),
    },
    Setting {
        section: "plan_mode",
        key: "mode",
        label: "Mode at start",
        values: &[
            ("interactive", "Interactive"),
            ("auto_plan", "AutoPlan"),
            ("full_auto", "FullAuto"),
        ],
        next_start: true,
        what: "What asks before a change. Shift+Tab changes it for this run only.",
        read: |config| match config.plan_mode.mode {
            PlanExecMode::Interactive => 0,
            PlanExecMode::AutoPlan => 1,
            PlanExecMode::FullAuto => 2,
        },
    },
    Setting {
        section: "tools",
        key: "profile",
        label: "Tool profile",
        values: &[("auto", "auto"), ("core", "core"), ("full", "full")],
        next_start: true,
        what: "The tools the model is offered. core leaves room in a small context window; \
               auto chooses by its size.",
        read: |config| match config.tools.profile {
            ToolProfile::Auto => 0,
            ToolProfile::Core => 1,
            ToolProfile::Full => 2,
        },
    },
    Setting {
        section: "memory",
        key: "long_term",
        label: "Long-term memory",
        values: OFF_ON,
        next_start: true,
        what: "Keep what was learned from one session to the next.",
        read: |config| config.memory.long_term.into(),
    },
];

impl Setting {
    fn toml(&self, value: usize) -> toml_edit::Value {
        match self.values[value].0 {
            "true" => true.into(),
            "false" => false.into(),
            text => text.into(),
        }
    }
}

/// State of the screen. It outlives it: what waits for the next start is not
/// in the configuration in use.
#[derive(Debug, Clone, Default)]
pub struct SettingsView {
    pub selected: usize,
    /// Values saved for the next start, by place in [`SETTINGS`].
    saved: BTreeMap<usize, usize>,
    /// Why the last change was not saved.
    pub error: Option<String>,
    /// The providers that refused their key during this run.
    refused: BTreeSet<String>,
    /// The user's configuration file. None: nothing is written.
    file: Option<PathBuf>,
}

pub(super) const KEY_ORDER: &str = "First found wins: environment, keyring, config.toml.";

/// What is known of a provider's API key. Never the key.
pub(super) struct KeyRow {
    pub provider: String,
    pub state: KeyState,
    /// Where it comes from, and how to change it.
    pub advice: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyState {
    Set,
    Refused,
    Absent,
    NotNeeded,
}

impl App {
    /// The file Settings changes: the user's own, never the project's.
    pub fn set_user_config(&mut self, file: Option<PathBuf>) {
        self.settings.file = file;
    }

    /// Open the screen on the setting `key`.
    pub(super) async fn open_settings_on(&mut self, key: &str) -> Result<()> {
        let place = SETTINGS.iter().position(|setting| setting.key == key);
        self.settings.selected = place.unwrap_or(0);
        self.switch_mode(AppMode::Settings).await
    }

    /// The value shown: the one saved, or the one in use.
    fn setting_value(&self, index: usize) -> usize {
        let saved = self.settings.saved.get(&index).copied();
        saved.unwrap_or_else(|| (SETTINGS[index].read)(&self.config))
    }

    pub(super) fn setting_shown(&self, index: usize) -> &'static str {
        SETTINGS[index].values[self.setting_value(index)].1
    }

    /// The file that decides this setting in place of the user's own.
    pub(super) fn setting_locked_by(&self, index: usize) -> Option<String> {
        let setting = &SETTINGS[index];
        let file = self.config.origin.of(setting.section, setting.key)?;
        Some(self.directory_shown(file))
    }

    pub(super) fn settings_rows(&self) -> usize {
        SETTINGS.len() + self.key_rows().len()
    }

    pub(super) async fn handle_settings_key(&mut self, event: KeyEvent) -> Result<()> {
        let (selected, rows) = (self.settings.selected, self.settings_rows());
        if let Some(to) = moved(&event, selected, rows) {
            self.settings.selected = to;
            self.settings.error = None;
        } else if keymap::BACK.pressed(&event) {
            self.settings.error = None;
            self.switch_mode(AppMode::Chat).await?;
        } else if let Some(setting) = SETTINGS.get(selected) {
            let now = self.setting_value(selected);
            let count = setting.values.len();
            if keymap::VALUE.pressed(&event) {
                let step = if event.code == KeyCode::Left {
                    count - 1
                } else {
                    1
                };
                self.change_setting(selected, (now + step) % count);
            } else if keymap::DEFAULT.pressed(&event) {
                self.change_setting(selected, (setting.read)(&Config::default()));
            }
        }
        Ok(())
    }

    fn change_setting(&mut self, index: usize, value: usize) {
        self.settings.error = None;
        if let Some(file) = self.setting_locked_by(index) {
            self.notify(format!("Set by {file}: change it there"));
        } else if value == self.setting_value(index) {
        } else if SETTINGS[index].values[value].0 == "full_auto" {
            self.confirm = Some(Confirm {
                question: "Start in FullAuto from now on?".to_string(),
                loses: "Nothing will ask before files are changed and commands are run, \
                        in every project, except for destructive git operations."
                    .to_string(),
                verb: "start in FullAuto",
                action: Confirmed::Setting(index, value),
            });
        } else {
            self.save_setting(index, value);
        }
    }

    pub(super) fn save_setting(&mut self, index: usize, value: usize) {
        let setting = &SETTINGS[index];
        let file = self.settings.file.as_deref();
        let saved = file
            .context("There is no configuration directory for this user")
            .and_then(|file| ui::set_key(file, setting.section, setting.key, setting.toml(value)));
        if let Err(e) = saved {
            self.settings.error = Some(format!("Not saved. {e:#}"));
            return;
        }
        if setting.next_start {
            self.settings.saved.insert(index, value);
            return;
        }
        let ui = &mut Arc::make_mut(&mut self.config).ui;
        let on = value == 1;
        match setting.key {
            "mouse" => ui.mouse = on,
            "animations" => ui.animations = on,
            "ascii" => ui.ascii = on,
            _ => ui.theme = [UiTheme::Dark, UiTheme::Light, UiTheme::Terminal][value],
        }
        self.theme = Theme::detect(ui);
    }

    /// A request of this provider ended. A refused key is marked until the
    /// provider answers.
    pub(super) fn note_key_answer(&mut self, error: Option<ErrorCategory>) {
        let provider = match self.provider_name() {
            "azure-openai" => "azure",
            name => name,
        }
        .to_string();
        match error {
            None => {
                self.settings.refused.remove(&provider);
            }
            Some(ErrorCategory::Authentication) => {
                self.settings.refused.insert(provider);
            }
            Some(_) => {}
        }
    }

    /// The providers and the state of their keys, as found at startup.
    pub(super) fn key_rows(&self) -> Vec<KeyRow> {
        let providers = &self.config.providers;
        let mut rows = Vec::new();
        for spec in builtin_specs() {
            // `[providers.openai]` can point at a server without keys.
            let local = spec.provider == "openai"
                && providers
                    .openai
                    .as_ref()
                    .and_then(|openai| openai.base_url.as_deref())
                    .is_some_and(is_local);
            let section = format!("providers.{}", spec.provider);
            rows.push(self.key_row(&spec, &section, local));
        }
        for (name, endpoint) in &providers.openai_compatible {
            if endpoint.enabled {
                let local = endpoint
                    .local
                    .unwrap_or_else(|| is_local(&endpoint.endpoint));
                let section = format!("providers.openai_compatible.{name}");
                rows.push(self.key_row(&key_spec(name, endpoint), &section, local));
            }
        }
        for (name, configured) in [
            ("ollama", providers.ollama.is_some()),
            ("llama-cpp", providers.llama_cpp.is_some()),
        ] {
            if configured || self.provider_name() == name {
                rows.push(KeyRow {
                    provider: name.to_string(),
                    state: KeyState::NotNeeded,
                    advice: "It runs on your own machines.".to_string(),
                });
            }
        }
        rows
    }

    fn key_row(&self, spec: &KeySpec, section: &str, local: bool) -> KeyRow {
        let provider = spec.provider.clone();
        let store = format!("crustly keyring set {provider}");
        let source = self.config.providers.key_sources.get(&provider);
        let state = match source {
            _ if self.settings.refused.contains(&provider) => KeyState::Refused,
            Some(_) => KeyState::Set,
            None if local => KeyState::NotNeeded,
            None => KeyState::Absent,
        };
        let advice = match source.map(|source| (source.source, &source.origin)) {
            Some((KeySource::Environment, variable)) => format!(
                "From the environment. Change the variable {variable}, then restart Crustly."
            ),
            Some((KeySource::Keyring, _)) => {
                format!("From the keyring. To change it: `{store}`, then restart Crustly.")
            }
            Some((KeySource::ConfigFile, _)) => {
                let file = self.config.origin.of(section, "api_key");
                let file = file.or(self.settings.file.as_deref());
                let file = file.map_or("config.toml".to_string(), |f| self.directory_shown(f));
                format!(
                    "From `api_key` under [{section}] in {file}. The keyring is safer: \
                     `{store}`, then remove it from the file."
                )
            }
            None => format!("To add one: `{store}`, then restart Crustly."),
        };
        KeyRow {
            provider,
            state,
            advice,
        }
    }
}

fn is_local(address: &str) -> bool {
    reqwest::Url::parse(address).is_ok_and(|url| endpoint_is_local(&url))
}

#[cfg(test)]
mod tests;

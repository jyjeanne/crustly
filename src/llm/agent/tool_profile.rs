//! Which tool schemas a request carries (`[tools] profile`).
//!
//! The 23 built-in tool schemas take about 4,800 tokens on every request. On
//! a large window that is noise; on the 8,192-token default of the local
//! providers it is most of the window. The `core` profile sends only the
//! tools needed to read, search, edit and run code, plus any configured
//! `extra` tools and MCP tools (which the user configured explicitly).

use super::profiles::SUBMIT_TOOL;
use crate::config::{McpExpose, ToolProfile};

/// Tools every profile exposes.
pub const CORE_TOOLS: &[&str] = &[
    "read_file",
    "edit_file",
    "write_file",
    "bash",
    "grep",
    "glob",
    "ls",
];

/// Read-only tools offered in Ask mode whatever the profile.
const ASK_TOOLS: &[&str] = &[
    "read_file",
    "grep",
    "glob",
    "ls",
    "git_inspect",
    "read_diagnostics",
    "repo_map",
];

/// Tools a Code request is never offered: it has a shell, and its prompt
/// must not grow for them. A sub-agent profile can list them.
const ASK_ONLY_TOOLS: &[&str] = &["git_inspect", "read_diagnostics"];

/// Context window at or above which the `auto` profile exposes every tool.
pub const AUTO_FULL_MIN_WINDOW: u32 = 32_768;

/// A tool profile resolved against one model's context window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSelection {
    core_only: bool,
    extra: Vec<String>,
    /// When set, exactly these tools and nothing else (a sub-agent profile).
    only: Option<Vec<String>>,
    /// MCP servers whose tools are not offered with every profile:
    /// (server name, setting). A server not listed is `Always`.
    mcp_exposure: Vec<(String, McpExpose)>,
    /// In a read-only request: the tools that can run in one. Hiding the
    /// others saves tokens and wrong attempts; what stops them is
    /// `ToolRegistry::read_only_refusal`.
    read_only: Option<Vec<String>>,
    /// Whether the request is in Ask mode.
    ask: bool,
    /// Whether `powershell` takes the place of `bash`: a list that names
    /// `bash` offers it.
    powershell: bool,
}

impl ToolSelection {
    /// Every tool.
    pub fn full() -> Self {
        Self {
            core_only: false,
            extra: Vec::new(),
            only: None,
            mcp_exposure: Vec::new(),
            read_only: None,
            ask: false,
            powershell: false,
        }
    }

    /// Exactly the tools in `names`. Uses the short system prompt, like the
    /// core profile.
    pub fn only(names: &[String]) -> Self {
        Self {
            core_only: true,
            extra: Vec::new(),
            only: Some(names.to_vec()),
            mcp_exposure: Vec::new(),
            read_only: None,
            ask: false,
            powershell: false,
        }
    }

    /// The same selection, with each MCP server's `expose` setting
    /// (`[[mcp.servers]] expose`).
    pub fn with_mcp_exposure(mut self, exposure: &[(String, McpExpose)]) -> Self {
        self.mcp_exposure = exposure.to_vec();
        self
    }

    /// The same selection for a read-only request, given the tools that can
    /// run in one; `ask` adds what Ask mode always offers.
    pub fn for_read_only(mut self, runnable: Vec<String>, ask: bool) -> Self {
        self.read_only = Some(runnable);
        self.ask = ask;
        self
    }

    /// The same selection, with at most the tools in `names`.
    pub fn limited_to(mut self, names: &[String]) -> Self {
        let kept = names.iter().filter(|n| self.exposes(n)).cloned().collect();
        self.only = Some(kept);
        self
    }

    /// Whether the request is in Ask mode.
    pub fn is_ask(&self) -> bool {
        self.ask
    }

    /// Whether an MCP tool (`mcp__<server>__<tool>`) is offered, by its
    /// server's setting.
    fn exposes_mcp(&self, name: &str) -> bool {
        let setting = self
            .mcp_exposure
            .iter()
            .find(|(server, _)| {
                name.strip_prefix("mcp__")
                    .and_then(|rest| rest.strip_prefix(server.as_str()))
                    .is_some_and(|rest| rest.starts_with("__"))
            })
            .map(|(_, setting)| *setting)
            .unwrap_or_default();
        match setting {
            McpExpose::Always => true,
            McpExpose::FullProfile => !self.core_only,
            McpExpose::Never => false,
        }
    }

    /// Resolve `profile` for a model with `context_window` tokens.
    pub fn resolve(profile: ToolProfile, extra: &[String], context_window: u32) -> Self {
        let core_only = match profile {
            ToolProfile::Full => false,
            ToolProfile::Core => true,
            ToolProfile::Auto => context_window < AUTO_FULL_MIN_WINDOW,
        };
        Self {
            core_only,
            extra: if core_only {
                extra.to_vec()
            } else {
                Vec::new()
            },
            only: None,
            mcp_exposure: Vec::new(),
            read_only: None,
            ask: false,
            powershell: false,
        }
    }

    /// Whether only the core set (plus extras and MCP tools) is exposed.
    pub fn is_core_only(&self) -> bool {
        self.core_only
    }

    /// The same selection, where `powershell` may take the place of `bash`
    /// (`ToolRegistry::powershell_is_the_shell`).
    pub fn with_powershell(mut self, powershell: bool) -> Self {
        self.powershell = powershell;
        self
    }

    /// Whether the tool registered as `name` is exposed. `name` must be the
    /// canonical registered name, not an alias.
    pub fn exposes(&self, name: &str) -> bool {
        self.lists(name) || (self.powershell && name == "powershell" && self.lists("bash"))
    }

    fn lists(&self, name: &str) -> bool {
        if let Some(runnable) = &self.read_only {
            if !runnable.iter().any(|n| n == name) {
                return false;
            }
        }
        if let Some(only) = &self.only {
            return only.iter().any(|n| n == name);
        }
        if self.ask && ASK_TOOLS.contains(&name) {
            return true;
        }
        // The architect gets its own tool by name, above.
        if ASK_ONLY_TOOLS.contains(&name) || (self.ask && name == SUBMIT_TOOL) {
            return false;
        }
        if name.starts_with("mcp__") {
            return self.exposes_mcp(name);
        }
        !self.core_only || CORE_TOOLS.contains(&name) || self.extra.iter().any(|e| e == name)
    }

    /// `"core"` or `"full"`, for messages to the model and the user.
    pub fn label(&self) -> &'static str {
        if self.only.is_some() {
            "sub-agent"
        } else if self.core_only {
            "core"
        } else {
            "full"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_takes_the_place_of_bash_in_every_list() {
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let core = ToolSelection::resolve(ToolProfile::Core, &[], 8192);
        assert!(!core.exposes("powershell"));
        let core = core.with_powershell(true);
        assert!(core.exposes("powershell"));
        assert!(!core.exposes("web_fetch"));
        assert!(core
            .clone()
            .limited_to(&names(&["bash"]))
            .exposes("powershell"));
        assert!(!core
            .clone()
            .limited_to(&names(&["read_file"]))
            .exposes("powershell"));

        let profile = |list| ToolSelection::only(&names(list)).with_powershell(true);
        assert!(profile(&["read_file", "bash"]).exposes("powershell"));
        assert!(!profile(&["read_file"]).exposes("powershell"));

        // Never in a read-only request.
        let read_only = core.for_read_only(names(&["read_file"]), true);
        assert!(!read_only.exposes("powershell"));
    }

    #[test]
    fn auto_uses_core_tools_below_32k_and_every_tool_above() {
        assert!(ToolSelection::resolve(ToolProfile::Auto, &[], 8192).is_core_only());
        assert!(ToolSelection::resolve(ToolProfile::Auto, &[], 32_767).is_core_only());
        assert!(!ToolSelection::resolve(ToolProfile::Auto, &[], 32_768).is_core_only());
        assert!(!ToolSelection::resolve(ToolProfile::Auto, &[], 200_000).is_core_only());
    }

    #[test]
    fn explicit_profiles_ignore_the_window() {
        assert!(ToolSelection::resolve(ToolProfile::Core, &[], 200_000).is_core_only());
        assert!(!ToolSelection::resolve(ToolProfile::Full, &[], 4096).is_core_only());
    }

    #[test]
    fn core_exposes_core_extra_and_mcp_tools_only() {
        let extra = vec!["plan".to_string()];
        let s = ToolSelection::resolve(ToolProfile::Core, &extra, 8192);
        for name in CORE_TOOLS {
            assert!(s.exposes(name), "{name} is a core tool");
        }
        assert!(s.exposes("plan"), "extra tools are exposed");
        assert!(
            s.exposes("mcp__github__list_issues"),
            "MCP tools are exposed"
        );
        assert!(!s.exposes("web_fetch"));
        assert!(!s.exposes("execute_code"));
    }

    #[test]
    fn an_allow_list_exposes_exactly_its_tools() {
        let s = ToolSelection::only(&["read_file".to_string(), "grep".to_string()]);
        assert!(s.exposes("read_file"));
        assert!(s.exposes("grep"));
        assert!(
            !s.exposes("edit_file"),
            "core tools outside the list are hidden"
        );
        assert!(!s.exposes("mcp__github__list_issues"), "MCP tools too");
        assert!(s.is_core_only(), "uses the short system prompt");
    }

    /// A server set to `full_profile` is hidden on a small window, and shown
    /// on a large one; `never` is always hidden; others stay `always`.
    #[test]
    fn mcp_exposure_follows_each_servers_setting() {
        let exposure = vec![
            ("okf".to_string(), McpExpose::FullProfile),
            ("noisy".to_string(), McpExpose::Never),
        ];
        let small =
            ToolSelection::resolve(ToolProfile::Auto, &[], 8192).with_mcp_exposure(&exposure);
        assert!(
            !small.exposes("mcp__okf__explore"),
            "hidden on an 8k window"
        );
        assert!(!small.exposes("mcp__noisy__ping"));
        assert!(
            small.exposes("mcp__github__list_issues"),
            "unlisted: always"
        );
        assert!(
            small.exposes("mcp__okfx__search"),
            "a server whose name only starts like another is its own"
        );

        let large =
            ToolSelection::resolve(ToolProfile::Auto, &[], 128_000).with_mcp_exposure(&exposure);
        assert!(large.exposes("mcp__okf__explore"));
        assert!(!large.exposes("mcp__noisy__ping"));
    }

    #[test]
    fn full_exposes_everything() {
        let s = ToolSelection::full();
        assert!(s.exposes("web_fetch"));
        assert!(s.exposes("plan"));
        assert_eq!(s.label(), "full");
    }
}

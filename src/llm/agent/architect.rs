//! The Architect / Editor workflow (docs/architect-editor.md).

use crate::llm::provider::Provider;

/// The warning shown when the main provider is local and the one a profile
/// names is not: what that role reads would leave the machine.
pub fn leaves_machine_warning(
    main: &dyn Provider,
    profile: &str,
    provider: &dyn Provider,
) -> Option<String> {
    (main.is_local() && !provider.is_local()).then(|| {
        format!(
            "The main provider '{}' is local, but [subagents.profiles.{profile}] uses '{}': \
             what this profile reads (your request, files) is sent there. Remove its `provider` \
             to keep everything local.",
            main.name(),
            provider.name(),
        )
    })
}

//! Commands never offered for execution by `--verify-commands` (§12.3).
//!
//! The list avoids obvious accidents. The real control is the approval of
//! each command.

const WORDS: &[&str] = &[
    "deploy", "publish", "release", "push", "upload", "apply", "upgrade", "destroy", "delete",
];

/// Whether a word of `command` names a dangerous subcommand or script
/// (`cargo publish`, `npm run deploy:prod`). Options are not matched, so
/// `cargo build --release` is still offered.
pub fn is_dangerous(command: &str) -> bool {
    command
        .split_whitespace()
        .filter(|word| !word.starts_with('-'))
        .flat_map(|word| word.split(|c: char| !c.is_alphanumeric()))
        .any(|part| WORDS.contains(&part.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subcommands_and_scripts_match_but_options_do_not() {
        for bad in [
            "cargo publish",
            "gh release create",
            "docker push x",
            "terraform apply",
            "helm upgrade",
            "npm run deploy:prod",
        ] {
            assert!(is_dangerous(bad), "{bad}");
        }
        for ok in [
            "cargo build --release",
            "cargo test",
            "npm run build",
            "./gradlew build",
        ] {
            assert!(!is_dangerous(ok), "{ok}");
        }
    }
}

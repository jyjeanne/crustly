//! Formatter, linter, test and commit configuration (stage 4).

use super::discovery::{Context, Facts};
use super::inventory::file_name;
use super::profile::{SourceRef, Stated};
use serde_json::json;

/// (file name, or prefix when it ends with `*`; convention; tool)
const CONFIG_FILES: &[(&str, &str, &str)] = &[
    ("rustfmt.toml", "formatter", "rustfmt"),
    (".rustfmt.toml", "formatter", "rustfmt"),
    (".prettierrc*", "formatter", "prettier"),
    ("prettier.config.*", "formatter", "prettier"),
    ("biome.json", "formatter", "biome"),
    ("biome.jsonc", "formatter", "biome"),
    (".clang-format", "formatter", "clang-format"),
    ("clippy.toml", "linter", "clippy"),
    (".clippy.toml", "linter", "clippy"),
    (".eslintrc*", "linter", "eslint"),
    ("eslint.config.*", "linter", "eslint"),
    ("ruff.toml", "linter", "ruff"),
    (".ruff.toml", "linter", "ruff"),
    (".flake8", "linter", "flake8"),
    (".pylintrc", "linter", "pylint"),
    (".golangci.yml", "linter", "golangci-lint"),
    (".golangci.yaml", "linter", "golangci-lint"),
    ("checkstyle.xml", "linter", "checkstyle"),
    ("pytest.ini", "test_framework", "pytest"),
    ("jest.config.*", "test_framework", "jest"),
    ("vitest.config.*", "test_framework", "vitest"),
    ("playwright.config.*", "test_framework", "playwright"),
    (".pre-commit-config.yaml", "commit_hooks", "pre-commit"),
    ("lefthook.yml", "commit_hooks", "lefthook"),
    ("commitlint.config.*", "commit_messages", "commitlint"),
    (".commitlintrc*", "commit_messages", "commitlint"),
    (".editorconfig", "editor", "editorconfig"),
];

fn entry(path: &str) -> Option<(&'static str, &'static str)> {
    let name = file_name(path);
    CONFIG_FILES
        .iter()
        .find(|(pattern, _, _)| match pattern.strip_suffix('*') {
            Some(prefix) => name.starts_with(prefix),
            None => name == *pattern,
        })
        .map(|(_, convention, tool)| (*convention, *tool))
}

pub fn is_config_file(path: &str) -> bool {
    entry(path).is_some()
}

/// The conventions whose configuration is in directory `dir` itself.
pub fn read(ctx: &Context, dir: &str, facts: &mut Facts) {
    for file in ctx.inventory.under(dir) {
        if super::inventory::parent_dir(&file.path) != dir {
            continue;
        }
        if let Some((convention, tool)) = entry(&file.path) {
            add(facts, dir, convention, tool, SourceRef::file(&file.path));
        }
    }
}

/// Record a convention, unless a stronger source already gave it.
pub fn add(facts: &mut Facts, dir: &str, convention: &str, tool: &str, source: SourceRef) {
    facts.add(
        "convention",
        dir,
        format!("convention.{convention}"),
        json!({ "tool": tool }),
        Stated::Declared,
        source,
    );
}

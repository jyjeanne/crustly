//! Stage 4: manifests, parsed and never executed. `build.gradle` and
//! `setup.py` are programs: only literal patterns are read.

mod cargo;
mod go;
mod jvm;
mod npm;
mod python;
pub mod tasks;

use super::discovery::{Context, Facts};
use super::inventory::join;
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ecosystem {
    Cargo,
    Npm,
    Gradle,
    Maven,
    Python,
    Go,
}

impl Ecosystem {
    pub const ALL: [Self; 6] = [
        Self::Cargo,
        Self::Npm,
        Self::Gradle,
        Self::Maven,
        Self::Python,
        Self::Go,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cargo => "cargo",
            Self::Npm => "npm",
            Self::Gradle => "gradle",
            Self::Maven => "maven",
            Self::Python => "python",
            Self::Go => "go",
        }
    }

    fn manifests(self) -> &'static [&'static str] {
        match self {
            Self::Cargo => &["Cargo.toml"],
            Self::Npm => &["package.json"],
            Self::Gradle => &[
                "build.gradle",
                "build.gradle.kts",
                "settings.gradle",
                "settings.gradle.kts",
            ],
            Self::Maven => &["pom.xml"],
            Self::Python => &["pyproject.toml", "setup.py"],
            Self::Go => &["go.mod", "go.work"],
        }
    }

    /// The manifest of this ecosystem in `dir`, if any.
    pub fn manifest_in(self, ctx: &Context, dir: &str) -> Option<String> {
        self.manifests()
            .iter()
            .map(|name| join(dir, name))
            .find(|path| ctx.inventory.contains(path))
    }
}

/// What a manifest says about its own project.
#[derive(Debug, Clone, Default)]
pub struct ManifestInfo {
    pub name: Option<String>,
    /// Directories of the declared members, relative to the root.
    pub members: Vec<String>,
    /// Whether the directory is itself a package, not only a workspace.
    pub is_package: bool,
}

/// Name and members only, for finding the projects.
pub fn info(ctx: &Context, dir: &str, ecosystem: Ecosystem) -> ManifestInfo {
    match ecosystem {
        Ecosystem::Cargo => cargo::info(ctx, dir),
        Ecosystem::Npm => npm::info(ctx, dir),
        Ecosystem::Gradle => jvm::gradle_info(ctx, dir),
        Ecosystem::Maven => jvm::maven_info(ctx, dir),
        Ecosystem::Python => python::info(ctx, dir),
        Ecosystem::Go => go::info(ctx, dir),
    }
}

/// Everything else, into `facts`.
pub fn read(
    ctx: &Context,
    dir: &str,
    ecosystem: Ecosystem,
    info: &ManifestInfo,
    facts: &mut Facts,
) {
    match ecosystem {
        Ecosystem::Cargo => cargo::read(ctx, dir, info, facts),
        Ecosystem::Npm => npm::read(ctx, dir, info, facts),
        Ecosystem::Gradle => jvm::read_gradle(ctx, dir, facts),
        Ecosystem::Maven => jvm::read_maven(ctx, dir, facts),
        Ecosystem::Python => python::read(ctx, dir, facts),
        Ecosystem::Go => go::read(ctx, dir, facts),
    }
}

/// The directories matching a workspace member pattern (`crates/*`), among
/// those that hold `manifest`.
fn member_dirs(ctx: &Context, dir: &str, patterns: &[String], manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    for pattern in patterns {
        let (negated, pattern) = match pattern.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, pattern.as_str()),
        };
        let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
        let Ok(glob) = glob::Pattern::new(&join(dir, pattern)) else {
            continue;
        };
        let options = glob::MatchOptions {
            require_literal_separator: true,
            ..Default::default()
        };
        let matches = |d: &str| glob.matches_with(d, options);
        if negated {
            found.retain(|d: &String| !matches(d));
            continue;
        }
        for file in &ctx.inventory.files {
            let parent = super::inventory::parent_dir(&file.path);
            if file.name() == manifest && parent != dir && matches(parent) {
                found.push(parent.to_string());
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// 1-based line of the first line of `text` for which `test` holds.
fn line_where(text: &str, test: impl Fn(&str) -> bool) -> Option<usize> {
    text.lines().position(|l| test(l.trim())).map(|i| i + 1)
}

fn source_at(path: &str, line: Option<usize>) -> super::profile::SourceRef {
    match line {
        Some(line) => super::profile::SourceRef::line(path, line),
        None => super::profile::SourceRef::file(path),
    }
}

/// Well-known frameworks by dependency name.
const FRAMEWORKS: &[(Ecosystem, &str, &str)] = &[
    (Ecosystem::Cargo, "axum", "axum"),
    (Ecosystem::Cargo, "actix-web", "actix-web"),
    (Ecosystem::Cargo, "rocket", "rocket"),
    (Ecosystem::Cargo, "tokio", "tokio"),
    (Ecosystem::Cargo, "ratatui", "ratatui"),
    (Ecosystem::Cargo, "bevy", "bevy"),
    (Ecosystem::Cargo, "tauri", "tauri"),
    (Ecosystem::Cargo, "leptos", "leptos"),
    (Ecosystem::Npm, "react", "react"),
    (Ecosystem::Npm, "next", "next"),
    (Ecosystem::Npm, "vue", "vue"),
    (Ecosystem::Npm, "nuxt", "nuxt"),
    (Ecosystem::Npm, "svelte", "svelte"),
    (Ecosystem::Npm, "@angular/core", "angular"),
    (Ecosystem::Npm, "express", "express"),
    (Ecosystem::Npm, "fastify", "fastify"),
    (Ecosystem::Npm, "@nestjs/core", "nestjs"),
    (Ecosystem::Npm, "electron", "electron"),
    (Ecosystem::Python, "django", "django"),
    (Ecosystem::Python, "flask", "flask"),
    (Ecosystem::Python, "fastapi", "fastapi"),
    (Ecosystem::Python, "starlette", "starlette"),
    (Ecosystem::Python, "torch", "pytorch"),
    (Ecosystem::Go, "github.com/gin-gonic/gin", "gin"),
    (Ecosystem::Go, "github.com/labstack/echo", "echo"),
    (Ecosystem::Go, "github.com/spf13/cobra", "cobra"),
    (Ecosystem::Maven, "org.springframework.boot", "spring-boot"),
    (Ecosystem::Gradle, "org.springframework.boot", "spring-boot"),
    (Ecosystem::Maven, "io.quarkus", "quarkus"),
    (Ecosystem::Gradle, "io.quarkus", "quarkus"),
];

fn framework(facts: &mut Facts, dir: &str, ecosystem: Ecosystem, dependency: &str, path: &str) {
    for (eco, name, framework) in FRAMEWORKS {
        // A Go module path may end with its major version.
        let matches = dependency == *name
            || (ecosystem == Ecosystem::Go
                && dependency
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with("/v")));
        if *eco == ecosystem && matches {
            facts.add(
                "framework",
                dir,
                format!("framework.{framework}"),
                json!({ "name": framework }),
                super::profile::Stated::Declared,
                super::profile::SourceRef::file(path),
            );
        }
    }
}

fn toolchain(
    facts: &mut Facts,
    dir: &str,
    name: &str,
    fields: &[(&str, Option<String>)],
    source: super::profile::SourceRef,
) {
    let mut value = serde_json::Map::new();
    for (field, text) in fields {
        if let Some(text) = text.as_deref().map(str::trim) {
            if super::text_filter::safe_version(text) {
                value.insert(field.to_string(), json!(text));
            }
        }
    }
    if !value.is_empty() {
        facts.add(
            "toolchain",
            dir,
            format!("toolchain.{name}"),
            value.into(),
            super::profile::Stated::Declared,
            source,
        );
    }
}

fn build_system(facts: &mut Facts, dir: &str, name: &str, path: &str) {
    facts.add(
        "build_system",
        dir,
        format!("build_system.{name}"),
        json!({ "name": name }),
        super::profile::Stated::Declared,
        super::profile::SourceRef::file(path),
    );
}

fn package_manager(facts: &mut Facts, dir: &str, name: &str, path: &str) {
    facts.add(
        "package_manager",
        dir,
        format!("package_manager.{name}"),
        json!({ "name": name }),
        super::profile::Stated::Declared,
        super::profile::SourceRef::file(path),
    );
}

fn entry_point(facts: &mut Facts, ctx: &Context, dir: &str, relative: &str) {
    let relative = relative.trim_start_matches("./");
    let path = join(dir, relative);
    if ctx.inventory.contains(&path) && super::text_filter::safe_path(relative) {
        facts.add(
            "entry_point",
            dir,
            format!("entry_point.{relative}"),
            json!({ "path": relative }),
            super::profile::Stated::Declared,
            super::profile::SourceRef::file(path),
        );
    }
}

fn description(facts: &mut Facts, dir: &str, text: Option<&str>, path: &str, line: Option<usize>) {
    if let Some(text) = text.and_then(super::text_filter::plain_sentence) {
        facts.add(
            "project",
            dir,
            "project.description".to_string(),
            json!({ "text": text }),
            super::profile::Stated::Declared,
            source_at(path, line),
        );
    }
}

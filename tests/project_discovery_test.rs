//! What `/init` reads from each kind of manifest, and what `--check`
//! compares (docs/project-intelligence.md §15.1).

use crustly::cli::project::run_check;
use crustly::project::check::CheckResult;
use crustly::project::discovery::discover;
use crustly::project::init::{self, InitConfig};
use crustly::project::inventory::InventoryOptions;
use crustly::project::profile::Profile;
use crustly::project::{write, StopSignal};
use std::path::Path;
use std::time::Duration;

fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    for (path, text) in files {
        write_file(dir.path(), path, text);
    }
    dir
}

fn write_file(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn stop() -> StopSignal {
    StopSignal::within(Duration::from_secs(60))
}

fn profile(files: &[(&str, &str)]) -> Profile {
    let dir = repository(files);
    discover(dir.path(), &InventoryOptions::default(), &stop())
        .unwrap()
        .profile
}

/// `key: value [mark]` of each finding of a sub-project, without the layout.
fn facts(profile: &Profile, subject: &str) -> Vec<String> {
    let mut facts: Vec<String> = profile
        .findings
        .iter()
        .filter(|f| f.subject == subject)
        .filter(|f| !["source_root", "component", "language"].contains(&f.category.as_str()))
        .map(|f| format!("{}: {} {}", f.key, f.summary(), f.evidence().mark()))
        .collect();
    facts.sort();
    facts
}

fn has(facts: &[String], expected: &[&str]) {
    for line in expected {
        assert!(facts.iter().any(|f| f == line), "no `{line}` in {facts:#?}");
    }
}

fn members(profile: &Profile) -> Vec<(&str, &str)> {
    let projects = profile.projects.iter();
    projects
        .map(|p| (p.path.as_str(), p.name.as_str()))
        .collect()
}

#[test]
fn python_with_uv() {
    let profile = profile(&[
        (
            "pyproject.toml",
            r#"
[project]
name = "shop"
description = "Sells things"
requires-python = ">=3.12"
dependencies = ["Django>=5", "requests"]
[project.optional-dependencies]
lint = ["mypy"]
[dependency-groups]
dev = ["pytest>=8", { include-group = "lint" }]
[build-system]
build-backend = "hatchling.build"
[tool.ruff.format]
quote-style = "single"
"#,
        ),
        ("uv.lock", ""),
        ("src/shop/app.py", "def main(): pass\n"),
    ]);
    assert_eq!(members(&profile), [(".", "shop")]);
    has(
        &facts(&profile, "."),
        &[
            "build_system.hatchling: hatchling ●",
            "command.format: uv run ruff format . ~",
            "command.lint: uv run ruff check . ~",
            "command.test: uv run pytest ~",
            "convention.formatter: ruff ●",
            "convention.test_framework: pytest ●",
            "convention.type_checker: mypy ●",
            "package_manager.uv: uv ●",
            "toolchain.python: >=3.12 ●",
        ],
    );
    let description = profile.find("project", ".", "project.description").unwrap();
    assert_eq!(description.text("text"), Some("Sells things"));
}

#[test]
fn python_with_poetry_and_with_only_setup_py() {
    let poetry = profile(&[(
        "pyproject.toml",
        r#"
[tool.poetry]
name = "old"
[tool.poetry.dependencies]
python = "^3.10"
[tool.poetry.group.dev.dependencies]
black = "*"
Pytest = "*"
"#,
    )]);
    assert_eq!(members(&poetry), [(".", "old")]);
    has(
        &facts(&poetry, "."),
        &[
            "command.format: poetry run black . ~",
            "command.test: poetry run pytest ~",
            "package_manager.poetry: poetry ●",
            "toolchain.python: ^3.10 ●",
        ],
    );

    let setup = profile(&[("setup.py", "import os\nos.system('echo no')\n")]);
    let setup = facts(&setup, ".");
    has(&setup, &["build_system.setuptools: setuptools ●"]);
    assert!(!setup.join("\n").contains("echo"), "{setup:#?}");
}

#[test]
fn go_module_and_workspace() {
    let module = profile(&[
        (
            "go.mod",
            "module example.com/team/server // main\n\ngo 1.23\n\nrequire (\n\tgithub.com/x/y v1.0.0\n)\n",
        ),
        ("main.go", "package main\nfunc main() {}\n"),
    ]);
    assert_eq!(members(&module), [(".", "server")]);
    has(
        &facts(&module, "."),
        &[
            "build_system.go: go ●",
            "command.build: go build ./... ~",
            "command.test: go test ./... ~",
            "entry_point.main.go: main.go ●",
            "toolchain.go: 1.23 ●",
        ],
    );

    let workspace = profile(&[
        (
            "go.work",
            "go 1.23\nuse (\n\t./api\n\t./missing\n)\nuse ./cli\n",
        ),
        ("api/go.mod", "module example.com/api\n"),
        ("cli/go.mod", "module example.com/cli\n"),
    ]);
    let text = workspace.to_json();
    assert!(text.contains("api") && text.contains("cli"), "{text}");
    assert!(!text.contains("missing"), "{text}");
}

#[test]
fn maven_with_and_without_its_wrapper() {
    let pom = r#"<?xml version="1.0"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <artifactId>bank</artifactId>
  <description>Moves money</description>
  <packaging>pom</packaging>
  <properties><java.version>21</java.version></properties>
  <modules><module>core/</module><module>gone</module></modules>
</project>"#;
    let core = "<project><artifactId>core</artifactId></project>";
    let mut files = vec![("pom.xml", pom), ("core/pom.xml", core)];
    let bare = profile(&files);
    has(
        &facts(&bare, "."),
        &[
            "build_system.maven: maven ●",
            "command.build: mvn package ~",
            "command.test: mvn test ~",
            "toolchain.java: 21 ●",
        ],
    );
    assert!(!bare.to_json().contains("gone"));
    files.push(("mvnw", "#!/bin/sh\n"));
    has(
        &facts(&profile(&files), "."),
        &["command.build: ./mvnw package ~"],
    );

    // Broken XML gives no fact, and no failure.
    let broken = profile(&[("pom.xml", "<project><artifactId>x</wrong>")]);
    assert!(broken.findings.iter().all(|f| f.category != "toolchain"));
}

#[test]
fn gradle_kotlin_application() {
    let gradle = profile(&[
        (
            "settings.gradle.kts",
            "rootProject.name = \"shop\"\ninclude(\":api\", \":libs:core\")\n",
        ),
        (
            "build.gradle.kts",
            "plugins {\n    application\n}\njava { toolchain { languageVersion = JavaLanguageVersion.of(21) } }\n",
        ),
        ("api/build.gradle.kts", ""),
        ("libs/core/build.gradle.kts", ""),
    ]);
    assert_eq!(gradle.projects[0].name, "shop");
    has(
        &facts(&gradle, "."),
        &[
            "build_system.gradle: gradle ●",
            "command.build: gradle build ~",
            "command.run: gradle run ~",
            "command.test: gradle test ~",
            "toolchain.java: 21 ●",
        ],
    );
    let java = gradle.find("toolchain", ".", "toolchain.java").unwrap();
    assert_eq!(java.sources[0].to_string(), "build.gradle.kts:4");
    let text = gradle.to_json();
    assert!(text.contains("libs/core"), "{text}");
}

async fn init(root: &Path) {
    let plan = init::prepare(root, InitConfig::default(), true, &stop())
        .await
        .unwrap();
    plan.commit(&write::lock(root).unwrap()).unwrap();
}

async fn check(root: &Path) -> CheckResult {
    run_check(root, InitConfig::default(), &stop())
        .await
        .unwrap()
}

fn assert_names(result: &CheckResult, expected: &str) {
    assert!(
        result.differences.iter().any(|d| d.contains(expected)),
        "no `{expected}` in {:#?}",
        result.differences
    );
}

#[tokio::test]
async fn check_names_what_changed() {
    let package = r#"{"name":"w","scripts":{"test":"vitest","build":"tsc"}}"#;
    let dir = repository(&[
        ("package.json", package),
        ("src/a.ts", "export const a = 1;\n"),
    ]);
    let root = dir.path();
    assert_names(&check(root).await, "there is no .crustly/project.json");
    init(root).await;
    assert_eq!(check(root).await, CheckResult::default());

    // Another package manager changes the commands.
    write_file(root, "pnpm-lock.yaml", "");
    assert_names(
        &check(root).await,
        "command.test: was npm test, now pnpm run test",
    );
    std::fs::remove_file(root.join("pnpm-lock.yaml")).unwrap();

    write_file(
        root,
        "package.json",
        r#"{"name":"w","scripts":{"test":"vitest"}}"#,
    );
    assert_names(
        &check(root).await,
        "command.build: no longer found, was npm run build",
    );
    write_file(root, "package.json", package);

    write_file(root, ".prettierrc", "{}");
    assert_names(&check(root).await, "convention.formatter: added, prettier");
    std::fs::remove_file(root.join(".prettierrc")).unwrap();

    write_file(root, "api/go.mod", "module example.com/api\n");
    assert_names(&check(root).await, "the list of projects changed");
    std::fs::remove_dir_all(root.join("api")).unwrap();
    assert_eq!(check(root).await, CheckResult::default());

    let guide = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
    write_file(root, "AGENTS.md", &guide.replace("npm test", "npm t"));
    assert_names(&check(root).await, "does not match .crustly/project.json");
    write_file(root, "AGENTS.md", "# Mine\n");
    assert_names(&check(root).await, "AGENTS.md has no Crustly block");
}

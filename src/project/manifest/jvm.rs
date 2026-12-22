//! Maven and Gradle.

use super::*;
use crate::project::profile::SourceRef;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

fn regex(pattern: &'static str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

static INCLUDE: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"(?m)^\s*include\s*\(?\s*((?:['"][\w:.\-/]+['"]\s*,?\s*)+)"#));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| regex(r#"['"]([\w:.\-/]+)['"]"#));
static ROOT_NAME: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"rootProject\.name\s*=\s*['"]([\w.\-]+)['"]"#));
static JAVA_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r#"(?:JavaLanguageVersion\.of\(\s*|(?:source|target)Compatibility\s*=?\s*(?:JavaVersion\.VERSION_)?['"]?)(\d+(?:[._]\d+)?)"#,
    )
});
static PLUGIN: LazyLock<Regex> = LazyLock::new(|| regex(r#"\bid\s*\(?\s*['"]([\w.\-]+)['"]"#));
static APPLICATION: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"(?m)^\s*(?:application|id\s*\(?\s*['"]application['"]\)?)\s*$"#));

fn gradle_files(ctx: &Context, dir: &str, stem: &str) -> Option<(String, String)> {
    [format!("{stem}.gradle"), format!("{stem}.gradle.kts")]
        .iter()
        .map(|name| join(dir, name))
        .find_map(|path| ctx.read(&path).map(|text| (path, text)))
}

pub fn gradle_info(ctx: &Context, dir: &str) -> ManifestInfo {
    let settings = gradle_files(ctx, dir, "settings");
    let mut members = Vec::new();
    let mut name = None;
    if let Some((_, text)) = &settings {
        for include in INCLUDE.captures_iter(text) {
            for module in QUOTED.captures_iter(&include[1]) {
                let path = module[1].trim_start_matches(':').replace(':', "/");
                let member = join(dir, &path);
                if ctx.inventory.has_dir(&member) {
                    members.push(member);
                }
            }
        }
        name = ROOT_NAME.captures(text).map(|c| c[1].to_string());
    }
    members.sort();
    members.dedup();
    ManifestInfo {
        name,
        members,
        is_package: gradle_files(ctx, dir, "build").is_some(),
    }
}

pub fn read_gradle(ctx: &Context, dir: &str, facts: &mut Facts) {
    let build = gradle_files(ctx, dir, "build");
    let Some((path, _)) = build.clone().or_else(|| gradle_files(ctx, dir, "settings")) else {
        return;
    };
    build_system(facts, dir, "gradle", &path);
    let mut runs = false;
    if let Some((path, text)) = &build {
        if let Some(version) = JAVA_VERSION.captures(text) {
            let line = text[..version.get(0).map_or(0, |m| m.start())]
                .matches('\n')
                .count()
                + 1;
            toolchain(
                facts,
                dir,
                "java",
                &[("version", Some(version[1].replace('_', ".")))],
                SourceRef::line(path, line),
            );
        }
        for plugin in PLUGIN.captures_iter(text) {
            framework(facts, dir, Ecosystem::Gradle, &plugin[1], path);
        }
        runs = APPLICATION.is_match(text);
    }
    let wrapper = join(dir, "gradlew");
    let (tool, source) = if ctx.inventory.contains(&wrapper) {
        ("./gradlew", wrapper)
    } else {
        ("gradle", path)
    };
    let mut actions = vec!["build", "test"];
    if runs {
        actions.push("run");
    }
    for action in actions {
        facts.usual(
            dir,
            action,
            &format!("{tool} {action}"),
            Ecosystem::Gradle,
            SourceRef::file(&source),
        );
    }
}

/// The text of each element of a pom, by its path (`project/name`).
fn pom(ctx: &Context, dir: &str) -> Option<BTreeMap<String, Vec<String>>> {
    use quick_xml::events::Event;
    let text = ctx.read(&join(dir, "pom.xml"))?;
    let mut reader = quick_xml::Reader::from_str(&text);
    let mut path: Vec<String> = Vec::new();
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) => {
                if path.len() >= 64 {
                    return None;
                }
                path.push(tag.local_name().as_ref().to_string());
            }
            Event::End(_) => {
                path.pop();
            }
            Event::Text(text) => {
                let text = text.xml10_content().trim().to_string();
                if !text.is_empty() {
                    found.entry(path.join("/")).or_default().push(text);
                }
            }
            Event::Eof => return Some(found),
            _ => {}
        }
    }
}

pub fn maven_info(ctx: &Context, dir: &str) -> ManifestInfo {
    let Some(pom) = pom(ctx, dir) else {
        return ManifestInfo::default();
    };
    let mut members: Vec<String> = pom
        .get("project/modules/module")
        .into_iter()
        .flatten()
        .map(|module| join(dir, module.trim_end_matches('/')))
        .filter(|path| ctx.inventory.has_dir(path))
        .collect();
    members.sort();
    members.dedup();
    let packaging = pom.get("project/packaging").and_then(|p| p.first());
    ManifestInfo {
        name: pom
            .get("project/artifactId")
            .and_then(|n| n.first())
            .cloned(),
        members,
        is_package: packaging.map(String::as_str) != Some("pom"),
    }
}

pub fn read_maven(ctx: &Context, dir: &str, facts: &mut Facts) {
    let Some(pom) = pom(ctx, dir) else {
        return;
    };
    let path = join(dir, "pom.xml");
    let first = |key: &str| pom.get(key).and_then(|v| v.first()).cloned();
    build_system(facts, dir, "maven", &path);
    let version = [
        "java.version",
        "maven.compiler.release",
        "maven.compiler.source",
    ]
    .iter()
    .find_map(|p| first(&format!("project/properties/{p}")));
    toolchain(
        facts,
        dir,
        "java",
        &[("version", version)],
        SourceRef::file(&path),
    );
    description(
        facts,
        dir,
        first("project/description").as_deref(),
        &path,
        None,
    );
    for key in [
        "project/parent/groupId",
        "project/dependencies/dependency/groupId",
        "project/dependencyManagement/dependencies/dependency/groupId",
        "project/build/plugins/plugin/groupId",
    ] {
        for group in pom.get(key).into_iter().flatten() {
            framework(facts, dir, Ecosystem::Maven, group, &path);
        }
    }
    let wrapper = join(dir, "mvnw");
    let (tool, source) = if ctx.inventory.contains(&wrapper) {
        ("./mvnw", wrapper)
    } else {
        ("mvn", path)
    };
    for (action, goal) in [("build", "package"), ("test", "test")] {
        facts.usual(
            dir,
            action,
            &format!("{tool} {goal}"),
            Ecosystem::Maven,
            SourceRef::file(&source),
        );
    }
}

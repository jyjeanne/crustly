use super::*;
use crate::project::profile::{SourceRef, Stated};
use serde_json::Value;

const LOCKFILES: &[(&str, &str)] = &[
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
    ("package-lock.json", "npm"),
];

fn manifest(ctx: &Context, dir: &str) -> Option<(String, Value)> {
    let text = ctx.read(&join(dir, "package.json"))?;
    let value = serde_json::from_str(&text).ok()?;
    Some((text, value))
}

pub fn info(ctx: &Context, dir: &str) -> ManifestInfo {
    let Some((_, package)) = manifest(ctx, dir) else {
        return ManifestInfo::default();
    };
    let list = package.get("workspaces").and_then(|w| {
        w.as_array()
            .or_else(|| w.get("packages").and_then(Value::as_array))
    });
    let mut patterns: Vec<String> = list
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    // pnpm lists its members in its own file: `packages:` then `- 'x/*'`.
    if let Some(text) = ctx.read(&join(dir, "pnpm-workspace.yaml")) {
        let mut inside = false;
        for line in text.lines() {
            if !line.starts_with([' ', '-']) {
                inside = line.trim_end() == "packages:";
            } else if inside {
                if let Some(item) = line.trim().strip_prefix("- ") {
                    patterns.push(item.trim().trim_matches(['"', '\'']).to_string());
                }
            }
        }
    }
    ManifestInfo {
        name: package
            .get("name")
            .and_then(Value::as_str)
            .map(String::from),
        members: member_dirs(ctx, dir, &patterns, "package.json"),
        is_package: true,
    }
}

/// The package manager, and the file that says so.
fn manager(ctx: &Context, dir: &str, package: &Value) -> Option<(&'static str, String)> {
    if let Some(field) = package.get("packageManager").and_then(Value::as_str) {
        let name = field.split('@').next().unwrap_or_default();
        if let Some((_, known)) = LOCKFILES.iter().find(|(_, m)| *m == name) {
            return Some((known, join(dir, "package.json")));
        }
    }
    LOCKFILES
        .iter()
        .find(|(file, _)| ctx.inventory.contains(&join(dir, file)))
        .map(|(file, manager)| (*manager, join(dir, file)))
}

pub fn read(ctx: &Context, dir: &str, info: &ManifestInfo, facts: &mut Facts) {
    let path = join(dir, "package.json");
    let Some((text, package)) = manifest(ctx, dir) else {
        return;
    };
    let line_of = |key: &str| {
        let quoted = format!("\"{key}\"");
        line_where(&text, move |l| {
            l.strip_prefix(&quoted)
                .is_some_and(|rest| rest.trim_start().starts_with(':'))
        })
    };
    let found = manager(ctx, dir, &package);
    let pm = found.as_ref().map_or("npm", |(name, _)| name);
    let pm_source = found.as_ref().map_or(path.as_str(), |(_, file)| file);
    package_manager(facts, dir, pm, pm_source);
    toolchain(
        facts,
        dir,
        "node",
        &[(
            "version",
            package
                .get("engines")
                .and_then(|e| e.get("node"))
                .and_then(Value::as_str)
                .map(String::from),
        )],
        source_at(&path, line_of("node")),
    );
    description(
        facts,
        dir,
        package.get("description").and_then(Value::as_str),
        &path,
        line_of("description"),
    );
    if let Some(main) = package.get("main").and_then(Value::as_str) {
        entry_point(facts, ctx, dir, main);
    }

    for member in std::iter::once(dir).chain(info.members.iter().map(String::as_str)) {
        let Some((_, package)) = manifest(ctx, member) else {
            continue;
        };
        for section in ["dependencies", "devDependencies"] {
            for name in package
                .get(section)
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(|m| m.keys())
            {
                framework(
                    facts,
                    dir,
                    Ecosystem::Npm,
                    name,
                    &join(member, "package.json"),
                );
            }
        }
    }

    // The call is recorded, never the script's body.
    let scripts = package.get("scripts").and_then(Value::as_object);
    for (name, body) in scripts.into_iter().flatten() {
        let Some(action) = tasks::action_of(name) else {
            continue;
        };
        if body
            .as_str()
            .is_some_and(|b| b.contains("no test specified"))
        {
            continue; // `npm init`'s placeholder
        }
        let run = match (pm, name.as_str()) {
            ("npm", "test" | "start") => format!("npm {name}"),
            ("yarn", _) => format!("yarn {name}"),
            (pm, _) => format!("{pm} run {name}"),
        };
        facts.command(
            dir,
            action,
            &run,
            Stated::Declared,
            match line_of(name) {
                Some(line) => SourceRef::line(&path, line),
                None => SourceRef::file(&path),
            },
            tasks::Origin::Script,
            Some(Ecosystem::Npm),
        );
    }
}

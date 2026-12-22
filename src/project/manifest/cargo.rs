use super::*;
use crate::project::profile::{SourceRef, Stated};
use toml::{Table, Value};

fn table(ctx: &Context, path: &str) -> Option<(String, Table)> {
    let text = ctx.read(path)?;
    let table = text.parse::<Table>().ok()?;
    Some((text, table))
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

pub fn info(ctx: &Context, dir: &str) -> ManifestInfo {
    let Some((_, manifest)) = table(ctx, &join(dir, "Cargo.toml")) else {
        return ManifestInfo::default();
    };
    let workspace = manifest.get("workspace");
    let mut patterns = strings(workspace.and_then(|w| w.get("members")));
    patterns.extend(
        strings(workspace.and_then(|w| w.get("exclude")))
            .into_iter()
            .map(|e| format!("!{e}")),
    );
    ManifestInfo {
        name: manifest
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .map(String::from),
        members: member_dirs(ctx, dir, &patterns, "Cargo.toml"),
        is_package: manifest.contains_key("package"),
    }
}

pub fn read(ctx: &Context, dir: &str, info: &ManifestInfo, facts: &mut Facts) {
    let path = join(dir, "Cargo.toml");
    let Some((text, manifest)) = table(ctx, &path) else {
        return;
    };
    let starts = |key: &'static str| move |l: &str| l.starts_with(key) && l.contains('=');
    build_system(facts, dir, "cargo", &path);

    // `rust-version.workspace = true` reads the workspace's own table.
    let field = |name: &str| -> Option<String> {
        let own = manifest.get("package").and_then(|p| p.get(name));
        let inherited = manifest
            .get("workspace")
            .and_then(|w| w.get("package"))
            .and_then(|p| p.get(name));
        own.and_then(Value::as_str)
            .or_else(|| inherited.and_then(Value::as_str))
            .map(String::from)
    };
    let mut version = field("rust-version");
    let mut source = source_at(&path, line_where(&text, starts("rust-version")));
    if version.is_none() {
        let toolchain_path = join(dir, "rust-toolchain.toml");
        if let Some((_, t)) = table(ctx, &toolchain_path) {
            version = t
                .get("toolchain")
                .and_then(|t| t.get("channel"))
                .and_then(Value::as_str)
                .map(String::from);
            source = SourceRef::file(toolchain_path);
        } else {
            source = source_at(&path, line_where(&text, starts("edition")));
        }
    }
    toolchain(
        facts,
        dir,
        "rust",
        &[("version", version), ("edition", field("edition"))],
        source,
    );
    description(
        facts,
        dir,
        field("description").as_deref(),
        &path,
        line_where(&text, starts("description")),
    );

    let mut has_binary = false;
    for package in std::iter::once(dir).chain(info.members.iter().map(String::as_str)) {
        let path = join(package, "Cargo.toml");
        let Some((_, manifest)) = table(ctx, &path) else {
            continue;
        };
        for section in ["dependencies", "workspace"] {
            let deps = match section {
                "workspace" => manifest
                    .get("workspace")
                    .and_then(|w| w.get("dependencies")),
                other => manifest.get(other),
            };
            for name in deps
                .and_then(Value::as_table)
                .into_iter()
                .flat_map(|t| t.keys())
            {
                framework(facts, dir, Ecosystem::Cargo, name, &path);
            }
        }
        if package == dir {
            for file in ["src/main.rs", "src/lib.rs"] {
                entry_point(facts, ctx, dir, file);
            }
            for bin in manifest
                .get("bin")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                has_binary = true;
                if let Some(path) = bin.get("path").and_then(Value::as_str) {
                    entry_point(facts, ctx, dir, path);
                }
            }
            has_binary |= ctx.inventory.contains(&join(dir, "src/main.rs"));
        }
    }

    let mut usual = vec![("build", "cargo build"), ("test", "cargo test")];
    if has_binary {
        usual.push(("run", "cargo run"));
    }
    if ctx.inventory.contains(&join(dir, "rustfmt.toml"))
        || ctx.inventory.contains(&join(dir, ".rustfmt.toml"))
    {
        usual.push(("format", "cargo fmt"));
    }
    for (action, run) in usual {
        facts.usual(dir, action, run, Ecosystem::Cargo, SourceRef::file(&path));
    }

    let config = join(dir, ".cargo/config.toml");
    if let Some((text, table)) = table(ctx, &config) {
        for name in table
            .get("alias")
            .and_then(Value::as_table)
            .into_iter()
            .flat_map(|t| t.keys())
        {
            if let Some(action) = tasks::action_of(name) {
                let prefix = format!("{name} ");
                let line = line_where(&text, |l| {
                    l.starts_with(&prefix) || l.starts_with(&format!("{name}="))
                });
                facts.command(
                    dir,
                    action,
                    &format!("cargo {name}"),
                    Stated::Declared,
                    source_at(&config, line),
                    tasks::Origin::Alias,
                    Some(Ecosystem::Cargo),
                );
            }
        }
    }
}

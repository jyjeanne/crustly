use super::*;
use crate::project::convention;
use crate::project::profile::SourceRef;
use toml::{Table, Value};

fn manifest(ctx: &Context, dir: &str) -> Option<Table> {
    ctx.read(&join(dir, "pyproject.toml"))?.parse().ok()
}

fn get<'a>(table: &'a Table, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    rest.iter().try_fold(table.get(*first)?, |v, k| v.get(k))
}

pub fn info(ctx: &Context, dir: &str) -> ManifestInfo {
    let name = manifest(ctx, dir).and_then(|m| {
        get(&m, &["project", "name"])
            .or_else(|| get(&m, &["tool", "poetry", "name"]))
            .and_then(Value::as_str)
            .map(String::from)
    });
    ManifestInfo {
        name,
        members: Vec::new(),
        is_package: true,
    }
}

/// The distribution name in a requirement: `Django>=4` gives `django`.
fn requirement(text: &str) -> String {
    text.trim()
        .split(|c: char| !(c.is_ascii_alphanumeric() || "-_.".contains(c)))
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub fn read(ctx: &Context, dir: &str, facts: &mut Facts) {
    let path = join(dir, "pyproject.toml");
    let Some(manifest) = manifest(ctx, dir) else {
        // setup.py is a program: its presence is all that is recorded.
        build_system(facts, dir, "setuptools", &join(dir, "setup.py"));
        return;
    };
    let text = |keys: &[&str]| {
        get(&manifest, keys)
            .and_then(Value::as_str)
            .map(String::from)
    };
    if let Some(backend) = text(&["build-system", "build-backend"]) {
        let name = backend.split(['.', ':', '_']).next().unwrap_or_default();
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()) {
            build_system(facts, dir, name, &path);
        }
    }
    let version = text(&["project", "requires-python"])
        .or_else(|| text(&["tool", "poetry", "dependencies", "python"]));
    toolchain(
        facts,
        dir,
        "python",
        &[("version", version)],
        SourceRef::file(&path),
    );
    let about =
        text(&["project", "description"]).or_else(|| text(&["tool", "poetry", "description"]));
    description(facts, dir, about.as_deref(), &path, None);

    let mut dependencies: Vec<String> = Vec::new();
    let mut add_list = |value: &Value| {
        for item in value.as_array().into_iter().flatten() {
            dependencies.extend(item.as_str().map(requirement));
        }
    };
    if let Some(list) = get(&manifest, &["project", "dependencies"]) {
        add_list(list);
    }
    for groups in [
        get(&manifest, &["project", "optional-dependencies"]),
        get(&manifest, &["dependency-groups"]),
    ] {
        for list in groups
            .and_then(Value::as_table)
            .into_iter()
            .flat_map(|t| t.values())
        {
            add_list(list);
        }
    }
    let tool = |name: &str| get(&manifest, &["tool", name]);
    for poetry in [
        get(&manifest, &["tool", "poetry", "dependencies"]),
        get(
            &manifest,
            &["tool", "poetry", "group", "dev", "dependencies"],
        ),
    ] {
        dependencies.extend(
            poetry
                .and_then(Value::as_table)
                .into_iter()
                .flat_map(|t| t.keys())
                .map(|k| k.to_ascii_lowercase()),
        );
    }
    for name in &dependencies {
        framework(facts, dir, Ecosystem::Python, name, &path);
    }
    let uses = |name: &str| tool(name).is_some() || dependencies.iter().any(|d| d == name);

    let (manager, lock, prefix) = if ctx.inventory.contains(&join(dir, "uv.lock")) {
        ("uv", join(dir, "uv.lock"), "uv run ")
    } else if tool("poetry").is_some() || ctx.inventory.contains(&join(dir, "poetry.lock")) {
        ("poetry", path.clone(), "poetry run ")
    } else {
        ("pip", path.clone(), "")
    };
    package_manager(facts, dir, manager, &lock);

    let source = || SourceRef::file(&path);
    if uses("pytest") || ctx.inventory.contains(&join(dir, "pytest.ini")) {
        facts.usual(
            dir,
            "test",
            &format!("{prefix}pytest"),
            Ecosystem::Python,
            source(),
        );
        convention::add(facts, dir, "test_framework", "pytest", source());
    }
    if uses("ruff") {
        facts.usual(
            dir,
            "lint",
            &format!("{prefix}ruff check ."),
            Ecosystem::Python,
            source(),
        );
        convention::add(facts, dir, "linter", "ruff", source());
    }
    if uses("black") {
        facts.usual(
            dir,
            "format",
            &format!("{prefix}black ."),
            Ecosystem::Python,
            source(),
        );
        convention::add(facts, dir, "formatter", "black", source());
    } else if get(&manifest, &["tool", "ruff", "format"]).is_some() {
        facts.usual(
            dir,
            "format",
            &format!("{prefix}ruff format ."),
            Ecosystem::Python,
            source(),
        );
        convention::add(facts, dir, "formatter", "ruff", source());
    }
    if uses("mypy") {
        convention::add(facts, dir, "type_checker", "mypy", source());
    }
}

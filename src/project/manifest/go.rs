use super::*;
use crate::project::profile::SourceRef;

/// The arguments of `directive` in a go.mod or go.work: `use ./a`, or a
/// parenthesised block. With the 1-based line of each.
fn directives(text: &str, directive: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut inside = false;
    for (i, line) in text.lines().enumerate() {
        let line = line.split("//").next().unwrap_or_default().trim();
        if inside {
            if line == ")" {
                inside = false;
            } else if !line.is_empty() {
                found.push((i + 1, line.to_string()));
            }
        } else if let Some(rest) = line.strip_prefix(directive) {
            let rest = rest.trim();
            if rest == "(" {
                inside = true;
            } else if line[directive.len()..].starts_with([' ', '\t']) {
                found.push((i + 1, rest.to_string()));
            }
        }
    }
    found
}

pub fn info(ctx: &Context, dir: &str) -> ManifestInfo {
    let module = ctx.read(&join(dir, "go.mod"));
    let mut members: Vec<String> = ctx
        .read(&join(dir, "go.work"))
        .map(|text| directives(&text, "use"))
        .unwrap_or_default()
        .into_iter()
        .map(|(_, path)| path.trim_start_matches("./").trim_matches('"').to_string())
        .filter(|path| !path.is_empty() && path != ".")
        .map(|path| join(dir, &path))
        .filter(|path| ctx.inventory.has_dir(path))
        .collect();
    members.sort();
    members.dedup();
    ManifestInfo {
        name: module.as_ref().and_then(|text| {
            directives(text, "module")
                .first()
                .map(|(_, m)| m.rsplit('/').next().unwrap_or(m).to_string())
        }),
        members,
        is_package: module.is_some(),
    }
}

pub fn read(ctx: &Context, dir: &str, facts: &mut Facts) {
    let Some(path) = Ecosystem::Go.manifest_in(ctx, dir) else {
        return;
    };
    let Some(text) = ctx.read(&path) else {
        return;
    };
    build_system(facts, dir, "go", &path);
    if let Some((line, version)) = directives(&text, "go").into_iter().next() {
        toolchain(
            facts,
            dir,
            "go",
            &[("version", Some(version))],
            SourceRef::line(&path, line),
        );
    }
    for (_, require) in directives(&text, "require") {
        let module = require.split_whitespace().next().unwrap_or_default();
        framework(facts, dir, Ecosystem::Go, module, &path);
    }
    entry_point(facts, ctx, dir, "main.go");
    if ctx.inventory.contains(&join(dir, "go.mod")) {
        for (action, run) in [("build", "go build ./..."), ("test", "go test ./...")] {
            facts.usual(dir, action, run, Ecosystem::Go, SourceRef::file(&path));
        }
    }
}

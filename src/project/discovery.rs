//! Stages 1 (sub-projects), 4 and 5: from the inventory to the findings.

use super::inventory::{self, join, parent_dir, Inventory, InventoryOptions};
use super::manifest::tasks::{script_call, Origin, ACTIONS};
use super::manifest::{self, Ecosystem, ManifestInfo};
use super::profile::{
    finding_id, Evidence, Finding, Kind, Profile, ProjectEntry, SourceRef, Stated, Unresolved,
};
use super::text_filter::safe_path;
use super::{convention, workflow, ProjectError, StopSignal};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

const MAX_PROJECTS: usize = 200;
/// Per sub-project: more would not fit the managed block anyway.
const MAX_COMPONENTS: usize = 200;

/// What the parsers read from.
pub struct Context<'a> {
    pub root: &'a Path,
    pub inventory: &'a Inventory,
    max_file_bytes: u64,
    cache: RefCell<HashMap<String, Option<String>>>,
    bytes_read: Cell<u64>,
}

impl<'a> Context<'a> {
    pub fn new(root: &'a Path, inventory: &'a Inventory, max_file_bytes: u64) -> Self {
        Self {
            root,
            inventory,
            max_file_bytes,
            cache: RefCell::default(),
            bytes_read: Cell::new(0),
        }
    }

    /// The text of an inventory file, read once. Ignored, secret-like and
    /// oversized files are not in the inventory or give `None`.
    pub fn read(&self, path: &str) -> Option<String> {
        if let Some(text) = self.cache.borrow().get(path) {
            return text.clone();
        }
        let index = self
            .inventory
            .files
            .binary_search_by(|f| f.path.as_str().cmp(path))
            .ok()?;
        let text =
            inventory::read_text(self.root, &self.inventory.files[index], self.max_file_bytes);
        let read = text.as_ref().map_or(0, |t| t.len() as u64);
        self.bytes_read.set(self.bytes_read.get() + read);
        self.cache
            .borrow_mut()
            .insert(path.to_string(), text.clone());
        text
    }
}

/// A command stated somewhere. The best one per action becomes a finding.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub subject: String,
    pub action: &'static str,
    pub run: String,
    pub cwd: String,
    pub level: Stated,
    pub source: SourceRef,
    pub origin: Origin,
    pub ecosystem: Option<Ecosystem>,
    /// Among candidates of the same origin, the lowest is preferred.
    pub penalty: u8,
}

/// What the parsers collect.
#[derive(Default)]
pub struct Facts {
    findings: BTreeMap<String, Finding>,
    pub commands: Vec<Candidate>,
}

impl Facts {
    /// Add a finding. The first statement of a fact is kept.
    pub fn add(
        &mut self,
        category: &str,
        subject: &str,
        key: String,
        value: Value,
        level: Stated,
        source: SourceRef,
    ) {
        self.findings
            .entry(finding_id(category, subject, &key))
            .or_insert_with(|| Finding::stated(category, subject, key, value, level, vec![source]));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn command(
        &mut self,
        dir: &str,
        action: &'static str,
        run: &str,
        level: Stated,
        source: SourceRef,
        origin: Origin,
        ecosystem: Option<Ecosystem>,
    ) {
        if let Some(run) = super::text_filter::command_line(run) {
            self.commands.push(Candidate {
                subject: dir.to_string(),
                action,
                run,
                cwd: dir.to_string(),
                level,
                source,
                origin,
                ecosystem,
                penalty: 0,
            });
        }
    }

    /// A command that is usual for `ecosystem` but stated nowhere.
    pub fn usual(
        &mut self,
        dir: &str,
        action: &'static str,
        run: &str,
        ecosystem: Ecosystem,
        source: SourceRef,
    ) {
        self.command(
            dir,
            action,
            run,
            Stated::Conventional,
            source,
            Origin::Usual,
            Some(ecosystem),
        );
    }
}

/// A weaker or conflicting statement, for the report and the review only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternative {
    /// The finding it competes with.
    pub id: String,
    pub summary: String,
    pub evidence: Evidence,
    pub source: String,
}

/// The result of discovery, before the map, roles and the user.
#[derive(Debug, Clone, Default)]
pub struct Discovered {
    pub profile: Profile,
    pub alternatives: Vec<Alternative>,
    pub files_seen: usize,
    pub bytes_read: u64,
    pub secret_files: usize,
    pub unreadable: usize,
}

struct Project {
    dir: String,
    name: String,
    ecosystems: Vec<(Ecosystem, ManifestInfo)>,
}

/// Run stages 1 to 5 on `root`, without the map.
pub fn discover(
    root: &Path,
    options: &InventoryOptions,
    stop: &StopSignal,
) -> Result<Discovered, ProjectError> {
    let started = std::time::Instant::now();
    let inventory = inventory::scan(root, options, stop)?;
    let ctx = Context::new(root, &inventory, options.max_file_bytes);
    let (projects, mut truncated) = find_projects(&ctx, root);
    truncated.extend(inventory.truncated.iter().cloned());

    let mut facts = Facts::default();
    let mut unresolved = Vec::new();
    let dirs: Vec<String> = projects.iter().map(|p| p.dir.clone()).collect();
    for project in &projects {
        if stop.cancelled() {
            return Err(ProjectError::Interrupted);
        }
        if stop.timed_out() {
            truncated.push("timeout".to_string());
            break;
        }
        let dir = &project.dir;
        for (ecosystem, info) in &project.ecosystems {
            manifest::read(&ctx, dir, *ecosystem, info, &mut facts);
        }
        manifest::tasks::read(&ctx, dir, &mut facts);
        convention::read(&ctx, dir, &mut facts);
        let ecosystems: Vec<Ecosystem> = project.ecosystems.iter().map(|(e, _)| *e).collect();
        workflow::read_readme(&ctx, dir, &ecosystems, &mut facts);
        read_layout(&ctx, project, &dirs, &mut facts);
        read_components(&ctx, project, &mut facts);
    }
    workflow::read_workflows(&ctx, &dirs, &mut facts);

    let mut alternatives = Vec::new();
    for project in &projects {
        choose_commands(project, &mut facts, &mut unresolved, &mut alternatives);
    }
    if !projects.is_empty() && !workflow::has_release_workflow(&ctx) {
        unresolved.push(Unresolved::new(
            "command",
            ".",
            "command.release",
            "How are releases made?",
        ));
    }

    let kind = match projects.as_slice() {
        [one] if one.ecosystems.iter().any(|(_, i)| !i.members.is_empty()) => Kind::Workspace,
        [] | [_] => Kind::Single,
        _ => Kind::Monorepo,
    };
    let profile = Profile {
        kind,
        projects: projects
            .iter()
            .map(|p| ProjectEntry {
                path: p.dir.clone(),
                name: p.name.clone(),
                ecosystem: p
                    .ecosystems
                    .first()
                    .map_or("none", |(e, _)| e.as_str())
                    .to_string(),
            })
            .collect(),
        findings: facts.findings.into_values().collect(),
        unresolved,
        truncated,
        ..Default::default()
    };
    tracing::debug!(
        elapsed_ms = started.elapsed().as_millis() as u64,
        projects = profile.projects.len(),
        findings = profile.findings.len(),
        "project discovery"
    );
    Ok(Discovered {
        profile,
        alternatives,
        files_seen: inventory.files.len(),
        bytes_read: ctx.bytes_read.get(),
        secret_files: inventory.secret_files,
        unreadable: inventory.unreadable,
    })
}

/// The projects: directories with a manifest that no workspace above them
/// declares as a member, or the root when there is none.
fn find_projects(ctx: &Context, root: &Path) -> (Vec<Project>, Vec<String>) {
    let mut dirs: BTreeSet<(usize, String)> = BTreeSet::new();
    for file in &ctx.inventory.files {
        if super::root::MANIFESTS.contains(&file.name())
            && inventory::is_project_location(&file.path)
        {
            let dir = parent_dir(&file.path);
            let depth = if dir == "." {
                0
            } else {
                dir.matches('/').count() + 1
            };
            dirs.insert((depth, dir.to_string()));
        }
    }
    let mut members: BTreeSet<(Ecosystem, String)> = BTreeSet::new();
    let mut projects = Vec::new();
    let mut truncated = Vec::new();
    for (_, dir) in dirs {
        // A module inside a Gradle or Maven member is declared by that
        // member, so members are followed even though they are no projects.
        let mut own = Vec::new();
        for ecosystem in Ecosystem::ALL {
            if ecosystem.manifest_in(ctx, &dir).is_none() {
                continue;
            }
            let info = manifest::info(ctx, &dir, ecosystem);
            for member in &info.members {
                members.insert((ecosystem, member.clone()));
            }
            if !members.contains(&(ecosystem, dir.clone())) {
                own.push((ecosystem, info));
            }
        }
        // A member of one ecosystem with an incidental manifest of another
        // (napi, pyo3) stays a member.
        let is_member = Ecosystem::ALL
            .iter()
            .any(|e| members.contains(&(*e, dir.clone())));
        if own.is_empty() || is_member || !safe_path(&dir) {
            continue;
        }
        if projects.len() == MAX_PROJECTS {
            truncated.push("max_projects".to_string());
            break;
        }
        let fallback = if dir == "." {
            root.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            inventory::file_name(&dir).to_string()
        };
        // The directory name of the root differs between clones: it is used
        // only when no manifest gives a name.
        let name = own
            .iter()
            .find_map(|(_, i)| i.name.clone())
            .filter(|n| safe_path(n))
            .unwrap_or(fallback);
        projects.push(Project {
            dir,
            name,
            ecosystems: own,
        });
    }
    if projects.is_empty() {
        // A repository without a manifest is still one project.
        projects.push(Project {
            dir: ".".to_string(),
            name: root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ecosystems: Vec::new(),
        });
    }
    projects.sort_by(|a: &Project, b| a.dir.cmp(&b.dir));
    (projects, truncated)
}

/// Whether `path` belongs to `project` and not to a project inside it.
fn owned<'a>(
    ctx: &'a Context,
    project: &'a str,
    all: &'a [String],
) -> impl Iterator<Item = &'a inventory::FileRecord> + 'a {
    let nested: Vec<String> = all
        .iter()
        .filter(|p| *p != project && (project == "." || p.starts_with(&format!("{project}/"))))
        .map(|p| format!("{p}/"))
        .collect();
    ctx.inventory
        .under(project)
        .filter(move |f| !nested.iter().any(|n| f.path.starts_with(n)))
}

/// Languages, and source, test and documentation roots.
fn read_layout(ctx: &Context, project: &Project, all: &[String], facts: &mut Facts) {
    let dir = &project.dir;
    let mut count: BTreeMap<&'static str, (usize, String)> = BTreeMap::new();
    let mut total = 0usize;
    for file in owned(ctx, dir, all) {
        if let Some(language) = file.language.filter(|l| l.is_code()) {
            total += 1;
            count
                .entry(language.as_str())
                .or_insert_with(|| (0, file.path.clone()))
                .0 += 1;
        }
    }
    for (language, (files, first)) in count {
        // A stray script is not one of the project's languages.
        if files * 10 >= total {
            facts.add(
                "language",
                dir,
                format!("language.{language}"),
                json!({ "name": language }),
                Stated::Declared,
                SourceRef::file(first),
            );
        }
    }
    let mut roots = |category: &str, names: &[&str], many: bool| {
        for name in names {
            let path = join(dir, name);
            let Some(first) = ctx.inventory.under(&path).next() else {
                continue;
            };
            facts.add(
                category,
                dir,
                format!("{category}.{name}"),
                json!({ "path": name }),
                Stated::Declared,
                SourceRef::file(&first.path),
            );
            if !many {
                break;
            }
        }
    };
    roots(
        "source_root",
        &["src/main/java", "src/main/kotlin", "src", "lib", "app"],
        false,
    );
    if project.ecosystems.iter().any(|(e, _)| *e == Ecosystem::Go) {
        roots("source_root", &["cmd", "internal", "pkg"], true);
    }
    roots(
        "test_root",
        &["src/test", "tests", "test", "__tests__", "spec"],
        false,
    );
    roots("doc_root", &["docs", "doc", "documentation"], false);
}

/// Members from manifests; without members, top-level modules.
fn read_components(ctx: &Context, project: &Project, facts: &mut Facts) {
    let dir = &project.dir;
    let mut found: Vec<(String, String)> = Vec::new();
    for (ecosystem, info) in &project.ecosystems {
        for member in &info.members {
            let source = ecosystem
                .manifest_in(ctx, member)
                .or_else(|| ctx.inventory.under(member).next().map(|f| f.path.clone()));
            if let Some(source) = source {
                found.push((member.clone(), source));
            }
        }
        if info.is_package {
            found.extend(modules(ctx, dir, *ecosystem));
        }
    }
    found.sort();
    found.dedup_by(|a, b| a.0 == b.0);
    let prefix = format!("{dir}/");
    for (path, source) in found.into_iter().take(MAX_COMPONENTS) {
        let relative = if dir == "." {
            path.as_str()
        } else {
            path.strip_prefix(&prefix).unwrap_or(&path)
        };
        if safe_path(relative) {
            facts.add(
                "component",
                dir,
                format!("component.{relative}"),
                json!({ "path": relative }),
                Stated::Declared,
                SourceRef::file(source),
            );
        }
    }
}

/// Direct sub-directories of `dir` that hold code, each with its first file.
fn code_dirs(ctx: &Context, dir: &str) -> Vec<(String, String)> {
    let skip = if dir == "." { 0 } else { dir.len() + 1 };
    let mut dirs: BTreeMap<String, String> = BTreeMap::new();
    for file in ctx.inventory.under(dir) {
        if !file.language.is_some_and(|l| l.is_code()) {
            continue;
        }
        if let Some((sub, _)) = file.path[skip..].split_once('/') {
            if !sub.starts_with('.') && inventory::is_project_location(&join(sub, "x")) {
                dirs.entry(join(dir, sub))
                    .or_insert_with(|| file.path.clone());
            }
        }
    }
    dirs.into_iter().collect()
}

fn code_files(ctx: &Context, dir: &str) -> usize {
    ctx.inventory
        .under(dir)
        .filter(|f| parent_dir(&f.path) == dir && f.language.is_some_and(|l| l.is_code()))
        .count()
}

fn modules(ctx: &Context, dir: &str, ecosystem: Ecosystem) -> Vec<(String, String)> {
    let starts: Vec<String> = match ecosystem {
        Ecosystem::Go => ["cmd", "internal", "pkg"]
            .iter()
            .map(|d| join(dir, d))
            .collect(),
        Ecosystem::Gradle | Ecosystem::Maven => ["src/main/java", "src/main/kotlin"]
            .iter()
            .map(|d| join(dir, d))
            .collect(),
        Ecosystem::Python => {
            let src = join(dir, "src");
            if ctx.inventory.has_dir(&src) {
                vec![src]
            } else {
                // Packages at the top: directories with an `__init__.py`.
                return code_dirs(ctx, dir)
                    .into_iter()
                    .filter_map(|(d, _)| {
                        let init = join(&d, "__init__.py");
                        ctx.inventory.contains(&init).then_some((d, init))
                    })
                    .collect();
            }
        }
        _ => vec![join(dir, "src")],
    };
    let mut found = Vec::new();
    for mut start in starts {
        // `com/example/app`: the first directory that branches or has code.
        if matches!(ecosystem, Ecosystem::Gradle | Ecosystem::Maven) {
            while code_files(ctx, &start) == 0 {
                match code_dirs(ctx, &start).as_slice() {
                    [(only, _)] => start = only.clone(),
                    _ => break,
                }
            }
        }
        for (path, first) in code_dirs(ctx, &start) {
            // A module that only groups others is replaced by them.
            let inner = code_dirs(ctx, &path);
            if inner.len() >= 2 && code_files(ctx, &path) <= 2 {
                found.extend(inner);
            } else {
                found.push((path, first));
            }
        }
    }
    // `mod.rs`, `index.ts`, `__init__.py` name the module better than its
    // first file.
    for (path, source) in &mut found {
        if let Some(index) = ["mod.rs", "index.ts", "index.js", "__init__.py"]
            .iter()
            .map(|n| join(path, n))
            .find(|p| ctx.inventory.contains(p))
        {
            *source = index;
        }
    }
    found
}

/// One command per action: the highest level wins. Statements of the same
/// level that disagree become a question instead of a finding.
fn choose_commands(
    project: &Project,
    facts: &mut Facts,
    unresolved: &mut Vec<Unresolved>,
    alternatives: &mut Vec<Alternative>,
) {
    let subject = project.dir.as_str();
    let primary = project.ecosystems.first().map(|(e, _)| *e);
    // `command.test` is the main ecosystem's; another one in the same
    // directory gets `command.test.npm`.
    let mut groups: BTreeMap<String, (&'static str, Vec<Candidate>)> = BTreeMap::new();
    for candidate in facts.commands.iter().filter(|c| c.subject == subject) {
        let key = match candidate.ecosystem {
            Some(e) if Some(e) != primary && primary.is_some() => {
                format!("command.{}.{}", candidate.action, e.as_str())
            }
            _ => format!("command.{}", candidate.action),
        };
        let group = groups
            .entry(key)
            .or_insert_with(|| (candidate.action, Vec::new()));
        group.1.push(candidate.clone());
    }
    for (key, (action, mut candidates)) in groups {
        candidates.sort_by(|a, b| {
            b.level
                .cmp(&a.level)
                .then(a.origin.cmp(&b.origin))
                .then(a.penalty.cmp(&b.penalty))
                .then(a.source.cmp(&b.source))
        });
        let level = candidates[0].level;
        // The preferred command of each origin at the highest level.
        let mut per_origin: BTreeMap<Origin, &Candidate> = BTreeMap::new();
        for c in candidates.iter().filter(|c| c.level == level) {
            per_origin.entry(c.origin).or_insert(c);
        }
        let id = finding_id("command", subject, &key);
        let same = |a: &Candidate, b: &Candidate| {
            script_call(&a.run) == script_call(&b.run) && a.cwd == b.cwd
        };
        let best = per_origin.values().copied().next().expect("not empty");
        // Several origins agree when CI calls the script or target itself.
        let winner = if per_origin.values().all(|c| same(c, best)) {
            Some(best)
        } else {
            per_origin
                .iter()
                .filter(|(origin, _)| **origin != Origin::Workflow)
                .map(|(_, c)| *c)
                .find(|c| {
                    candidates
                        .iter()
                        .any(|w| w.origin == Origin::Workflow && same(w, c))
                })
        };
        match winner {
            Some(winner) => {
                let mut sources: Vec<SourceRef> = candidates
                    .iter()
                    .filter(|c| c.level == level && same(c, winner))
                    .map(|c| c.source.clone())
                    .collect();
                sources.truncate(3);
                let finding = Finding::stated(
                    "command",
                    subject,
                    key.clone(),
                    json!({ "run": winner.run, "cwd": winner.cwd }),
                    level,
                    sources,
                );
                facts.findings.insert(id.clone(), finding);
            }
            None => {
                let options: Vec<String> = per_origin
                    .values()
                    .map(|c| format!("{} ({})", c.run, c.source))
                    .collect();
                unresolved.push(Unresolved::new(
                    "command",
                    subject,
                    &key,
                    format!("Which command to {action}: {}?", options.join(" or ")),
                ));
            }
        }
        let mut seen: Vec<String> = winner.map(|w| script_call(&w.run)).into_iter().collect();
        for c in &candidates {
            let call = script_call(&c.run);
            if !seen.contains(&call) {
                seen.push(call);
                alternatives.push(Alternative {
                    id: id.clone(),
                    summary: c.run.clone(),
                    evidence: c.level.into(),
                    source: c.source.to_string(),
                });
            }
        }
    }
    let has_test = facts.findings.values().any(|f| {
        f.category == "command" && f.subject == subject && f.key.starts_with("command.test")
    }) || unresolved
        .iter()
        .any(|u| u.subject == subject && u.key.starts_with("command.test"));
    if !has_test {
        unresolved.push(Unresolved::new(
            "command",
            subject,
            "command.test",
            if subject == "." {
                "How are the tests run?".to_string()
            } else {
                format!("How are the tests of {subject} run?")
            },
        ));
    }
    debug_assert!(facts.commands.iter().all(|c| ACTIONS.contains(&c.action)));
}

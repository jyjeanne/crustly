//! Stage 9: what `/init` found and wrote, as text and JSON (spec §11.2).

use super::init::{FileAction, ItemKind, Plan};
use super::profile::{Finding, Kind};
use crate::llm::agent::project_memory;
use serde_json::{json, Value};

/// Facts about the run that are not in the plan.
#[derive(Debug, Clone, Default)]
pub struct RunFacts {
    pub written: Vec<String>,
    /// `--dry-run` or `--diff`: nothing was written, by request.
    pub dry: bool,
    pub elapsed: std::time::Duration,
    /// Model name, whether it is local, descriptions, tokens in and out.
    pub model: Option<ModelUse>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModelUse {
    pub name: String,
    pub local: bool,
    pub described: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn first_source(f: &Finding) -> String {
    f.sources
        .first()
        .map(ToString::to_string)
        .unwrap_or_default()
}

fn action_text(action: FileAction, dry: bool) -> &'static str {
    match (action, dry) {
        (FileAction::Created, false) => "created",
        (FileAction::Updated, false) => "updated",
        (FileAction::Created, true) => "would be created",
        (FileAction::Updated, true) => "would be updated",
        (FileAction::Unchanged, _) => "unchanged",
        (FileAction::Kept, _) => "kept: its block was edited by hand",
        (FileAction::Proposed, _) => "not created: accept it in the review",
    }
}

/// How much of the notes file `path` is read at each window, in percent.
fn loaded(plan: &Plan, path: &str, after: &[u8]) -> Vec<(u32, u32, bool)> {
    let text = String::from_utf8_lossy(after);
    [8_192u32, 32_768, 131_072]
        .into_iter()
        .map(|window| {
            let budget = project_memory::notes_budget(window);
            let share = project_memory::loaded_share(&plan.root, path, &text, budget);
            (window, share.percent, share.block_cut)
        })
        .collect()
}

pub fn text(plan: &Plan, facts: &RunFacts) -> String {
    let profile = &plan.profile;
    let name = profile
        .projects
        .iter()
        .find(|p| p.path == ".")
        .map_or("monorepo", |p| p.name.as_str());
    let languages: Vec<&str> = profile
        .of("language", ".")
        .iter()
        .filter_map(|f| f.text("name"))
        .collect();
    let kind = match profile.kind {
        Kind::Single => "single project",
        Kind::Workspace => "workspace",
        Kind::Monorepo => "monorepo",
    };
    let mut out = format!("Project: {name} ({kind}");
    if !languages.is_empty() {
        out.push_str(&format!(", {}", languages.join(", ")));
    }
    out.push_str(")\n");

    let commands: Vec<&Finding> = profile
        .findings
        .iter()
        .filter(|f| f.category == "command")
        .collect();
    if !commands.is_empty() {
        out.push_str("\nCommands\n");
        let mut rows: Vec<(String, String, String)> = commands
            .iter()
            .map(|f| {
                let place = if f.subject == "." {
                    String::new()
                } else {
                    format!("{}: ", f.subject)
                };
                (
                    format!("{} {place}{}", f.evidence().mark(), f.name()),
                    f.summary(),
                    first_source(f),
                )
            })
            .collect();
        // By name, whatever the mark.
        rows.sort_by(|a, b| a.0.chars().skip(1).cmp(b.0.chars().skip(1)));
        let width = |i: usize| {
            rows.iter()
                .map(|r| if i == 0 { &r.0 } else { &r.1 }.chars().count())
                .max()
                .unwrap_or(0)
                .min(60)
        };
        let (first, second) = (width(0), width(1));
        for (mark, run, source) in &rows {
            out.push_str(&format!("  {mark:first$}  {run:second$}  {source}\n"));
        }
        for a in plan.alternatives.iter().take(10) {
            out.push_str(&format!(
                "    also: {} {} ({})\n",
                a.evidence.mark(),
                a.summary,
                a.source
            ));
        }
    }

    let components = profile
        .findings
        .iter()
        .filter(|f| f.category == "component")
        .count();
    out.push_str(&format!("\nComponents ({components})"));
    if let Some(model) = &facts.model {
        out.push_str(&format!(
            "      Descriptions: {} written by {}{}",
            model.described,
            model.name,
            if model.local { " (local)" } else { "" }
        ));
    }
    out.push('\n');
    if !profile.unresolved.is_empty() {
        out.push_str(&format!("Unresolved ({})\n", profile.unresolved.len()));
        for question in &profile.unresolved {
            out.push_str(&format!("  {}\n", question.question));
        }
    }
    let contradictions = plan.contradictions();
    if !contradictions.is_empty() {
        out.push_str("Your text differs from what was found\n");
        for line in contradictions {
            out.push_str(&format!("  {line}\n"));
        }
    }

    out.push_str("\nFiles\n");
    let mut cut = false;
    for file in plan.files() {
        out.push_str(&format!(
            "  {}  {}",
            file.path,
            action_text(file.action, facts.dry)
        ));
        if let Some(line) = file.inserted_at {
            if file.action != FileAction::Proposed {
                out.push_str(&format!(", block at line {line}"));
            }
        }
        if let Some(tokens) = file.block_tokens {
            out.push_str(&format!(", {tokens} tokens"));
        }
        out.push('\n');
        if file.block_tokens.is_some() && !file.path.contains('/') {
            let shares = loaded(plan, &file.path, &file.after);
            let texts: Vec<String> = shares
                .iter()
                .map(|(window, percent, _)| format!("{}k: {percent}%", window / 1024))
                .collect();
            out.push_str(&format!("    loaded at {}\n", texts.join("   ")));
            cut |= shares.iter().any(|(_, _, cut)| *cut);
        }
    }
    if cut {
        out.push_str("  Warning: the block is cut on small context windows.\n");
    }
    if plan.config.project_json && super::write::is_hidden_from_git(&plan.root) {
        out.push_str(
            "  .crustly/ is ignored by a .gitignore of this repository, so project.json cannot \
             be committed.\n  To allow it, replace that rule with `.crustly/*` and \
             `!.crustly/project.json`.\n",
        );
    }
    if plan.existing.claude_only {
        out.push_str("  CLAUDE.md is not changed. Add a line `@AGENTS.md` to it to share them.\n");
    }

    if let Some((files, symbols)) = plan.map_counts {
        out.push_str(&format!(
            "\nMap: {} files, {} symbols\n",
            thousands(files),
            thousands(symbols)
        ));
    }
    out.push_str(&format!(
        "Listed {} files, read {:.1} MB.",
        thousands(plan.found.files_seen),
        plan.found.bytes_read as f64 / 1e6
    ));
    if let Some(model) = &facts.model {
        out.push_str(&format!(
            " Model: {} in, {} out.",
            model.input_tokens, model.output_tokens
        ));
    }
    out.push_str(&format!(" {:.1} s\n", facts.elapsed.as_secs_f64()));
    if !profile.truncated.is_empty() {
        out.push_str(&format!(
            "Limits reached: {}\n",
            profile.truncated.join(", ")
        ));
    }
    for warning in plan.warnings.iter().chain(&facts.warnings) {
        out.push_str(&format!("Warning: {warning}\n"));
    }
    if facts.written.is_empty() && !facts.dry {
        out.push_str("No changes.\n");
    }
    out
}

pub fn json(plan: &Plan, facts: &RunFacts) -> Value {
    let changes: Vec<Value> = plan
        .items()
        .into_iter()
        .map(|i| {
            json!({
                "change": match i.kind {
                    ItemKind::Added => "added",
                    ItemKind::Modified => "modified",
                    ItemKind::Removed => "removed",
                    ItemKind::Description => "description",
                },
                "id": i.id, "subject": i.subject, "key": i.key,
                "old": i.old, "new": i.new,
            })
        })
        .collect();
    let files: Vec<Value> = plan
        .files()
        .into_iter()
        .map(|f| {
            json!({
                "path": f.path,
                "action": f.action,
                "block_tokens": f.block_tokens,
            })
        })
        .collect();
    let profile: Value =
        serde_json::from_str(&plan.profile.to_json()).expect("the profile is valid JSON");
    json!({
        "profile": profile,
        "changes": changes,
        "files": files,
        "written": facts.written,
        "dry_run": facts.dry,
        "contradictions": plan.contradictions(),
        "map": plan.map_counts.map(|(files, symbols)| json!({"files": files, "symbols": symbols})),
        "files_seen": plan.found.files_seen,
        "bytes_read": plan.found.bytes_read,
        "secret_files": plan.found.secret_files,
        "unreadable_files": plan.found.unreadable,
        "model": facts.model.as_ref().map(|m| json!({
            "name": m.name, "local": m.local, "described": m.described,
            "input_tokens": m.input_tokens, "output_tokens": m.output_tokens,
        })),
        "warnings": plan.warnings.iter().chain(&facts.warnings).collect::<Vec<_>>(),
        "elapsed_ms": facts.elapsed.as_millis() as u64,
    })
}

//! `crustly project init --check` (spec §10): are the committed artifacts
//! still what discovery would give? No model, no map, nothing written.

use super::block::{self, BLOCK_VERSION};
use super::discovery::Discovered;
use super::init::{merge, sources_hash, Existing, InitConfig};
use super::profile::Profile;
use std::path::Path;

#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CheckResult {
    /// Why the artifacts are stale. Empty: up to date.
    pub differences: Vec<String>,
    /// Reported, but not failures.
    pub notes: Vec<String>,
}

pub fn check(
    root: &Path,
    config: &InitConfig,
    existing: &Existing,
    found: &Discovered,
) -> CheckResult {
    let mut result = CheckResult::default();
    if !config.project_json {
        // Nothing committed to compare with but the block: is it what the
        // next run would write?
        if config.agents_md {
            let (profile, _) = merge(root, existing.profile.as_ref(), found);
            check_blocks(config, existing, &profile, &mut result);
        }
        return result;
    }
    let Some(profile) = &existing.profile else {
        result
            .differences
            .push("there is no .crustly/project.json".to_string());
        return result;
    };
    if config.agents_md {
        check_blocks(config, existing, profile, &mut result);
    }
    check_findings(root, profile, found, &mut result.differences);
    result
}

fn check_blocks(
    config: &InitConfig,
    existing: &Existing,
    profile: &Profile,
    result: &mut CheckResult,
) {
    for (subject, file) in &existing.notes {
        let Some(block) = &file.block else {
            if subject == "." {
                result
                    .differences
                    .push(format!("{} has no Crustly block", file.path));
            }
            continue;
        };
        if block.version < BLOCK_VERSION {
            result.notes.push(format!(
                "{} has an older block format (v={}), upgraded at the next /init",
                file.path, block.version
            ));
            continue;
        }
        let expected = block::render(profile, subject, config.block_max_tokens);
        if !config.project_json {
            // What a component holds comes from the map, which is not built
            // here: only that each one still exists is checked.
            let (written, paths) = block::split_components(&block.content);
            let known = profile.components(subject);
            if written != block::split_components(&expected).0 {
                result
                    .differences
                    .push(format!("the block in {} is out of date", file.path));
            }
            for path in paths {
                if !known.iter().any(|f| f.text("path") == Some(path)) {
                    result.differences.push(format!(
                        "{}: component {path} is no longer found",
                        file.path
                    ));
                }
            }
        } else if block.content != expected {
            result.differences.push(format!(
                "the block in {} does not match .crustly/project.json",
                file.path
            ));
        }
    }
}

fn check_findings(root: &Path, committed: &Profile, found: &Discovered, out: &mut Vec<String>) {
    let label = |subject: &str, key: &str| match subject {
        "." => key.to_string(),
        subject => format!("{key} ({subject})"),
    };
    for new in &found.profile.findings {
        let label = label(&new.subject, &new.key);
        match committed.get(&new.id) {
            None if committed.dismissed.contains(&new.id) => {}
            None => out.push(format!("{label}: added, {}", new.summary())),
            Some(old) if old.is_from_user() => {}
            Some(old) if old.value_hash != new.value_hash => out.push(format!(
                "{label}: was {}, now {}",
                old.summary(),
                new.summary()
            )),
            Some(old) if old.base_evidence() != new.evidence() => out.push(format!(
                "{label}: evidence was {}, now {}",
                old.base_evidence().mark(),
                new.evidence().mark()
            )),
            Some(old) => {
                let lapsed = old
                    .verified()
                    .is_some_and(|v| v.sources_hash != sources_hash(root, new));
                if lapsed {
                    out.push(format!("{label}: its sources changed since it was run"));
                }
            }
        }
    }
    for old in &committed.findings {
        if !old.is_from_user()
            && super::init::is_known_category(&old.category)
            && found.profile.get(&old.id).is_none()
        {
            out.push(format!(
                "{}: no longer found, was {}",
                label(&old.subject, &old.key),
                old.summary()
            ));
        }
    }
    let places = |p: &Profile| {
        p.projects
            .iter()
            .map(|p| (p.path.clone(), p.ecosystem.clone()))
            .collect::<Vec<_>>()
    };
    if places(committed) != places(&found.profile) || committed.kind != found.profile.kind {
        out.push("the list of projects changed".to_string());
    }
}

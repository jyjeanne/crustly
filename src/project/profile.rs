//! Findings and `.crustly/project.json` (spec §6, §10).

use super::{sha256_hex, ProjectError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: &str = "2.0.0";
const SCHEMA_MAJOR: &str = "2";

/// How a fact is known, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Evidence {
    /// Written by a model.
    Inferred,
    /// Usual for this ecosystem, stated nowhere.
    Conventional,
    /// Stated in README or CONTRIBUTING, or by the user.
    Documented,
    /// Stated in a manifest, task file or CI workflow.
    Declared,
    /// Crustly ran it successfully, and its sources have not changed since.
    Executed,
}

impl Evidence {
    pub fn mark(self) -> &'static str {
        match self {
            Self::Executed => "✔",
            Self::Declared => "●",
            Self::Documented => "○",
            Self::Conventional => "~",
            Self::Inferred => "⚠",
        }
    }
}

/// The levels discovery may give. `Executed` needs a [`RunProof`] and
/// `Inferred` only exists on a [`Role`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stated {
    Conventional,
    Documented,
    Declared,
}

impl From<Stated> for Evidence {
    fn from(level: Stated) -> Self {
        match level {
            Stated::Conventional => Self::Conventional,
            Stated::Documented => Self::Documented,
            Stated::Declared => Self::Declared,
        }
    }
}

/// Given by the command runner once a command succeeded.
pub struct RunProof(());

impl RunProof {
    /// Only for the code that ran the command: `status` is its result.
    pub fn from_exit_status(status: &std::process::ExitStatus) -> Option<Self> {
        status.success().then_some(Self(()))
    }
}

/// Where a fact comes from. `User` is an answer or an edit in the review.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceRef {
    File { file: String, line: Option<u32> },
    User,
}

impl SourceRef {
    pub fn file(path: impl Into<String>) -> Self {
        Self::File {
            file: path.into(),
            line: None,
        }
    }

    pub fn line(path: impl Into<String>, line: usize) -> Self {
        Self::File {
            file: path.into(),
            line: u32::try_from(line).ok(),
        }
    }
}

impl std::fmt::Display for SourceRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { file, line: None } => f.write_str(file),
            Self::File {
                file,
                line: Some(line),
            } => write!(f, "{file}:{line}"),
            Self::User => f.write_str("you"),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SourceJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    user: bool,
}

impl Serialize for SourceRef {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::File { file, line } => SourceJson {
                file: Some(file.clone()),
                line: *line,
                user: false,
            },
            Self::User => SourceJson {
                file: None,
                line: None,
                user: true,
            },
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for SourceRef {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let json = SourceJson::deserialize(d)?;
        match json.file {
            Some(file) => Ok(Self::File {
                file,
                line: json.line,
            }),
            None if json.user => Ok(Self::User),
            None => Err(serde::de::Error::custom("a source needs `file` or `user`")),
        }
    }
}

/// A component's description, always [`Evidence::Inferred`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Role {
    pub text: String,
    pub model: String,
    pub prompt_version: u32,
}

/// What follows from ranking or a model. Never compared by `--check`:
/// ordinary code edits change it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Derived {
    pub order: u32,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
}

/// What an executed command falls back to when its sources change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verified {
    pub base: Evidence,
    pub sources_hash: String,
}

/// One discrete fact. Built with [`Finding::stated`], which computes the ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub category: String,
    pub subject: String,
    pub key: String,
    pub value: Value,
    pub value_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Derived>,
    evidence: Evidence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verified: Option<Verified>,
    pub sources: Vec<SourceRef>,
}

/// The first 16 hex digits of a SHA-256.
fn short_hash(bytes: &[u8]) -> String {
    sha256_hex(bytes)[..16].to_string()
}

/// Stable identity of a finding: it does not cover the value.
pub fn finding_id(category: &str, subject: &str, key: &str) -> String {
    let mut bytes = Vec::new();
    for part in [category, subject, key] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    short_hash(&bytes)
}

/// Hash of the canonical JSON of `value`.
pub fn value_hash(value: &Value) -> String {
    short_hash(sorted(value).to_string().as_bytes())
}

/// `value` with object keys in byte order. Explicit, because serde_json's
/// `preserve_order` feature (used by the `ollama` build) changes map order.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let ordered: BTreeMap<&String, Value> =
                map.iter().map(|(k, v)| (k, sorted(v))).collect();
            Value::Object(ordered.into_iter().map(|(k, v)| (k.clone(), v)).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

impl Finding {
    pub fn stated(
        category: &str,
        subject: &str,
        key: impl Into<String>,
        value: Value,
        level: Stated,
        mut sources: Vec<SourceRef>,
    ) -> Self {
        debug_assert!(!sources.is_empty());
        let key = key.into();
        sources.sort();
        sources.dedup();
        Self {
            id: finding_id(category, subject, &key),
            category: category.to_string(),
            subject: subject.to_string(),
            value_hash: value_hash(&value),
            value: sorted(&value),
            key,
            derived: None,
            evidence: level.into(),
            verified: None,
            sources,
        }
    }

    pub fn evidence(&self) -> Evidence {
        self.evidence
    }

    pub fn verified(&self) -> Option<&Verified> {
        self.verified.as_ref()
    }

    /// The level without counting a run: what discovery alone would say.
    pub fn base_evidence(&self) -> Evidence {
        self.verified.as_ref().map_or(self.evidence, |v| v.base)
    }

    /// Record that the command ran successfully with these sources.
    pub fn mark_executed(&mut self, _proof: RunProof, sources_hash: String) {
        self.verified = Some(Verified {
            base: self.base_evidence(),
            sources_hash,
        });
        self.evidence = Evidence::Executed;
    }

    /// Take over an earlier run of the same command, if it still holds:
    /// same value, same sources.
    pub fn keep_execution(&mut self, earlier: &Finding, sources_hash: &str) {
        if let Some(verified) = &earlier.verified {
            if earlier.value_hash == self.value_hash && verified.sources_hash == sources_hash {
                self.verified = Some(Verified {
                    base: self.evidence,
                    sources_hash: sources_hash.to_string(),
                });
                self.evidence = Evidence::Executed;
            }
        }
    }

    pub fn is_from_user(&self) -> bool {
        self.sources.contains(&SourceRef::User)
    }

    /// This finding as the user's own, with `value`.
    pub fn as_user(&self, value: Value) -> Self {
        let mut finding = Self::stated(
            &self.category,
            &self.subject,
            self.key.clone(),
            value,
            Stated::Documented,
            vec![SourceRef::User],
        );
        finding.derived = self.derived.clone();
        finding
    }

    pub fn text(&self, field: &str) -> Option<&str> {
        self.value.get(field).and_then(Value::as_str)
    }

    /// The part of the key after the category: `test` in `command.test`.
    pub fn name(&self) -> &str {
        self.key.split_once('.').map_or(&self.key, |(_, n)| n)
    }

    /// The value in one line, for the review and the report.
    pub fn summary(&self) -> String {
        if let Some(run) = self.text("run") {
            return match self.text("cwd") {
                Some(cwd) if cwd != "." => format!("{run}  (in {cwd})"),
                _ => run.to_string(),
            };
        }
        match &self.value {
            Value::Object(map) => map
                .iter()
                .map(|(k, v)| match v {
                    Value::String(s) if map.len() == 1 => s.clone(),
                    Value::String(s) => format!("{k} {s}"),
                    other => format!("{k} {other}"),
                })
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectEntry {
    pub path: String,
    pub name: String,
    pub ecosystem: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unresolved {
    /// The id the finding would have.
    pub id: String,
    pub question: String,
    /// The sub-project and key it answers.
    #[serde(default = "root_subject", skip_serializing_if = "is_root_subject")]
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

fn root_subject() -> String {
    ".".to_string()
}

fn is_root_subject(subject: &str) -> bool {
    subject == "."
}

impl Unresolved {
    pub fn new(category: &str, subject: &str, key: &str, question: impl Into<String>) -> Self {
        Self {
            id: finding_id(category, subject, key),
            question: question.into(),
            subject: subject.to_string(),
            key: key.to_string(),
        }
    }
}

/// `single` (one project), `workspace` (one with members) or `monorepo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Single,
    Workspace,
    Monorepo,
}

/// All findings, serialised as `.crustly/project.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub schema_version: String,
    pub kind: Kind,
    pub projects: Vec<ProjectEntry>,
    pub findings: Vec<Finding>,
    #[serde(default)]
    pub unresolved: Vec<Unresolved>,
    #[serde(default)]
    pub truncated: Vec<String>,
    /// Ids of findings the user turned down: not proposed again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dismissed: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            kind: Kind::Single,
            projects: Vec::new(),
            findings: Vec::new(),
            unresolved: Vec::new(),
            truncated: Vec::new(),
            dismissed: Vec::new(),
        }
    }
}

impl Profile {
    /// Read a `project.json`. Unknown fields are accepted within the same
    /// major version; another major is refused.
    pub fn parse(text: &str) -> Result<Self, ProjectError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|e| ProjectError::Schema(format!(".crustly/project.json: {e}")))?;
        let version = value
            .get("schema_version")
            .and_then(Value::as_str)
            .unwrap_or("none");
        if version.split('.').next() != Some(SCHEMA_MAJOR) {
            return Err(ProjectError::Schema(format!(
                ".crustly/project.json has schema version {version}; this Crustly reads \
                 {SCHEMA_MAJOR}.x"
            )));
        }
        let mut profile: Self = serde_json::from_value(value)
            .map_err(|e| ProjectError::Schema(format!(".crustly/project.json: {e}")))?;
        for finding in &mut profile.findings {
            // The file may have been edited: ids and hashes are recomputed.
            finding.id = finding_id(&finding.category, &finding.subject, &finding.key);
            finding.value_hash = value_hash(&finding.value);
            finding.value = sorted(&finding.value);
        }
        profile.normalize();
        Ok(profile)
    }

    /// The file's exact content: arrays sorted, fixed key order, LF.
    pub fn to_json(&self) -> String {
        let mut profile = self.clone();
        profile.schema_version = SCHEMA_VERSION.to_string();
        profile.normalize();
        let mut text =
            serde_json::to_string_pretty(&profile).expect("a profile is plain JSON data");
        text.push('\n');
        text
    }

    fn normalize(&mut self) {
        self.findings.sort_by(|a, b| a.id.cmp(&b.id));
        self.findings.dedup_by(|a, b| a.id == b.id);
        self.projects.sort_by(|a, b| a.path.cmp(&b.path));
        self.unresolved.sort_by(|a, b| a.id.cmp(&b.id));
        self.unresolved.dedup_by(|a, b| a.id == b.id);
        self.truncated.sort();
        self.truncated.dedup();
        self.dismissed.sort();
        self.dismissed.dedup();
    }

    pub fn get(&self, id: &str) -> Option<&Finding> {
        self.findings.iter().find(|f| f.id == id)
    }

    pub fn find(&self, category: &str, subject: &str, key: &str) -> Option<&Finding> {
        self.get(&finding_id(category, subject, key))
    }

    /// The findings of a category for one sub-project, by key.
    pub fn of<'a>(&'a self, category: &str, subject: &str) -> Vec<&'a Finding> {
        let mut found: Vec<&Finding> = self
            .findings
            .iter()
            .filter(|f| f.category == category && f.subject == subject)
            .collect();
        found.sort_by(|a, b| a.key.cmp(&b.key));
        found
    }

    /// The components of a sub-project, most central first.
    pub fn components(&self, subject: &str) -> Vec<&Finding> {
        let mut found = self.of("component", subject);
        found.sort_by_key(|f| {
            (
                f.derived.as_ref().map_or(u32::MAX, |d| d.order),
                f.key.clone(),
            )
        });
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_and_hashes_match_the_specification() {
        assert_eq!(
            finding_id("component", ".", "component.src/llm/agent"),
            "d67be6a473ba6442"
        );
        assert_eq!(
            finding_id("command", ".", "command.test"),
            "df502aca17bdda07"
        );
        assert_eq!(
            finding_id("command", ".", "command.release"),
            "82361e9d58503805"
        );
        assert_eq!(
            value_hash(&json!({ "path": "src/llm/agent" })),
            "a25372576368d68b"
        );
        assert_eq!(
            value_hash(&json!({ "run": "cargo test --features openai,ollama", "cwd": "." })),
            "60c2d4cb6fc70a12"
        );
    }

    fn command(run: &str) -> Finding {
        Finding::stated(
            "command",
            ".",
            "command.test",
            json!({ "run": run, "cwd": "." }),
            Stated::Declared,
            vec![SourceRef::line("ci.yml", 3)],
        )
    }

    #[test]
    fn a_new_value_keeps_the_id() {
        let (a, b) = (command("x"), command("y"));
        assert_eq!(a.id, b.id);
        assert_ne!(a.value_hash, b.value_hash);
    }

    #[test]
    fn json_round_trips_and_is_stable() {
        let mut profile = Profile {
            findings: vec![command("b"), command("x").as_user(json!("text"))],
            ..Default::default()
        };
        profile.findings[1].key = "command.other".into();
        profile.findings[1].id = finding_id("command", ".", "command.other");
        let text = profile.to_json();
        let read = Profile::parse(&text).unwrap();
        assert_eq!(read.to_json(), text);
        assert!(text.ends_with("}\n") && !text.contains('\r'));
        assert!(read.findings.iter().any(Finding::is_from_user));
    }

    #[test]
    fn unknown_fields_are_accepted_and_other_majors_refused() {
        let ok =
            r#"{"schema_version":"2.7.0","kind":"single","projects":[],"findings":[],"new":1}"#;
        assert!(Profile::parse(ok).is_ok());
        let bad = ok.replace("2.7.0", "3.0.0");
        assert!(matches!(Profile::parse(&bad), Err(ProjectError::Schema(_))));
        assert!(Profile::parse("not json").is_err());
    }

    #[test]
    fn an_execution_lapses_with_its_sources() {
        let mut ran = command("x");
        ran.verified = Some(Verified {
            base: Evidence::Declared,
            sources_hash: "h1".into(),
        });
        ran.evidence = Evidence::Executed;
        let mut same = command("x");
        same.keep_execution(&ran, "h1");
        assert_eq!(same.evidence(), Evidence::Executed);
        assert_eq!(same.base_evidence(), Evidence::Declared);
        let mut changed = command("x");
        changed.keep_execution(&ran, "h2");
        assert_eq!(changed.evidence(), Evidence::Declared);
        assert!(changed.verified().is_none());
    }
}

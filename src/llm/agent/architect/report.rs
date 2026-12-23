//! What applying a proposal led to (docs/architect-editor.md §9).

use crate::llm::agent::proposal::is_sensitive;
use crate::plan::{PlanDocument, RoleUsage, TaskStatus};
use serde::Serialize;
use std::fmt;

/// The result of the project's check, which Crustly runs itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "result")]
pub enum Check {
    Passed {
        command: String,
    },
    Failed {
        command: String,
    },
    /// Denied, not installed, or it did not end in time.
    NotVerified {
        command: String,
        why: String,
    },
    NotConfigured,
    /// A step failed first.
    NotRun,
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Passed { command } => write!(f, "{command}: passed"),
            Self::Failed { command } => write!(f, "{command}: FAILED"),
            Self::NotVerified { command, why } => write!(f, "{command}: not verified ({why})"),
            Self::NotConfigured => f.write_str("none configured"),
            Self::NotRun => f.write_str("not run"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    Failed,
    Cancelled,
    /// The user stopped it to have the proposal revised.
    Revise,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedFile {
    pub path: String,
    pub change: &'static str,
    /// Lines added and removed, when known.
    pub lines: Option<(usize, usize)>,
}

impl fmt::Display for ChangedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut notes = Vec::new();
        if self.change != "modified" {
            notes.push(self.change.to_string());
        }
        if let Some((added, removed)) = self.lines {
            let counts: Vec<String> = [('+', added), ('-', removed)]
                .iter()
                .filter(|(_, n)| *n > 0)
                .map(|(sign, n)| format!("{sign}{n}"))
                .collect();
            if !counts.is_empty() {
                notes.push(counts.join(" "));
            }
        }
        match notes.is_empty() {
            true => f.write_str(&self.path),
            false => write!(f, "{} ({})", self.path, notes.join(", ")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub outcome: Outcome,
    /// Why it did not complete.
    pub failure: Option<String>,
    pub steps_done: usize,
    pub steps_total: usize,
    pub changed: Vec<ChangedFile>,
    pub unchanged: Vec<String>,
    /// Files changed that the proposal does not name; `None` when that
    /// cannot be told (not a Git repository).
    pub outside: Option<Vec<String>>,
    /// Calls the user or the policy refused.
    pub denied: Vec<String>,
    pub check: Check,
    pub architect: RoleUsage,
    pub editor: RoleUsage,
    /// Acceptance criteria. Crustly never marks one as met.
    pub to_verify: Vec<String>,
}

impl Report {
    /// The exit code of `crustly architect apply`.
    pub fn exit_code(&self) -> i32 {
        match (self.outcome, &self.check) {
            (Outcome::Cancelled | Outcome::Revise, _) => 1,
            (_, Check::Failed { .. }) => 3,
            (Outcome::Completed, Check::NotVerified { .. }) => 3,
            (Outcome::Completed, _) => 0,
            _ => 1,
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |items: &[String]| match items.is_empty() {
            true => "none".to_string(),
            false => items.join(", "),
        };
        let outcome = match self.outcome {
            Outcome::Completed => "completed",
            Outcome::Failed => "FAILED",
            Outcome::Cancelled => "cancelled",
            Outcome::Revise => "stopped for a revision",
        };
        writeln!(f, "Architect/Editor: {outcome}")?;
        if let Some(why) = &self.failure {
            writeln!(f, "  Reason     {why}")?;
        }
        writeln!(f, "  Steps      {}/{}", self.steps_done, self.steps_total)?;
        let changed: Vec<String> = self.changed.iter().map(ToString::to_string).collect();
        writeln!(f, "  Changed    {}", list(&changed))?;
        writeln!(f, "  Unchanged  {}", list(&self.unchanged))?;
        match &self.outside {
            Some(files) => writeln!(f, "  Outside    {}", list(files))?,
            None => writeln!(
                f,
                "  Outside    unknown (no Git repository to compare with)"
            )?,
        }
        if !self.denied.is_empty() {
            writeln!(f, "  Denied     {}", list(&self.denied))?;
        }
        writeln!(f, "  Check      {}", self.check)?;
        write!(
            f,
            "  Cost       architect {} | editor {} | total ${:.3}, {} tokens",
            role(&self.architect),
            role(&self.editor),
            self.architect.cost + self.editor.cost,
            tokens(&self.architect) + tokens(&self.editor)
        )?;
        for (i, criterion) in self.to_verify.iter().enumerate() {
            let label = if i == 0 { "To verify" } else { "" };
            write!(f, "\n  {label:<9}  [ ] {criterion}")?;
        }
        Ok(())
    }
}

fn tokens(usage: &RoleUsage) -> u64 {
    u64::from(usage.input_tokens) + u64::from(usage.output_tokens)
}

/// `model $0.041`, for one role.
fn role(usage: &RoleUsage) -> String {
    match usage.model.is_empty() {
        true => "not started".to_string(),
        false => format!("{} ${:.3}", usage.model, usage.cost),
    }
}

/// The proposal as text, for the review and `crustly architect show`.
pub fn review_text(plan: &PlanDocument) -> String {
    let mut out = String::new();
    let mut section = |title: &str, body: String| {
        if !body.trim().is_empty() {
            // Indented, so that no line of the architect's text can pass for
            // a heading of the review.
            let body = body.replace('\n', "\n  ");
            out.push_str(&format!("{title}\n  {body}\n\n"));
        }
    };
    let bullets = |items: &[String]| {
        items
            .iter()
            .map(|i| format!("  • {i}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let empty = Default::default();
    let meta = plan.architect.as_ref().unwrap_or(&empty);
    section(
        &format!("# {}", plan.title),
        format!(
            "Status: {} · revision {} · {}",
            plan.status,
            meta.revision,
            role(&meta.usage)
        ),
    );
    section("## Request", meta.request.clone());
    section("## Summary", plan.description.clone());
    let mut sensitive: Vec<String> = Vec::new();
    for task in &plan.tasks {
        let done = match task.status {
            TaskStatus::Completed => " ✓",
            TaskStatus::Failed => " ✗",
            TaskStatus::InProgress => " (interrupted)",
            _ => "",
        };
        let mut body = task.description.clone();
        for file in &task.files {
            body.push_str(&format!("\n  {} {}", file.operation, file.path));
            if is_sensitive(&file.path) && !sensitive.contains(&file.path) {
                sensitive.push(file.path.clone());
            }
        }
        if !task.acceptance_criteria.is_empty() {
            body.push_str("\n  Accepted when:\n");
            body.push_str(&bullets(&task.acceptance_criteria));
        }
        if let Some(notes) = &task.notes {
            body.push_str(&format!("\n  Note: {notes}"));
        }
        section(
            &format!("## Step {}: {}{done}", task.order, task.title),
            body,
        );
    }
    if !sensitive.is_empty() {
        section(
            "## ! This proposal also changes",
            format!(
                "{}\n  These can run code later or change permissions.",
                bullets(&sensitive)
            ),
        );
    }
    section("## Open questions", bullets(&meta.open_questions));
    section("## Assumptions", bullets(&meta.assumptions));
    section("## Out of scope", bullets(&meta.out_of_scope));
    section("## Risks", bullets(&plan.risks));
    section(
        "## Suggested checks (not run)",
        bullets(&meta.suggested_checks),
    );
    section("## Warnings", bullets(&meta.warnings));
    out.trim_end().to_string()
}

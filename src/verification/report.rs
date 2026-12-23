//! What a verification found, and the verdict on it (§8.1, §9.5).

use super::check::{Check, Kind};
use super::diagnostics::{fingerprint, Diagnostic, Origin, Severity};
use super::output::plain;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// How one check ended. Its exit code decides between the first two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
    TimedOut,
    /// A check it depends on failed.
    Blocked,
    /// The program was not found, or did not start.
    Unavailable,
    /// Not trusted, or denied by the policy.
    Refused,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::TimedOut => "timed out",
            Self::Blocked => "blocked",
            Self::Unavailable => "not available",
            Self::Refused => "not allowed",
        }
    }

    pub fn mark(self) -> &'static str {
        match self {
            Self::Passed => "✔",
            Self::Failed => "✘",
            _ => "–",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    #[serde(rename = "id")]
    pub check_id: String,
    pub kind: Kind,
    pub outcome: Outcome,
    pub required: bool,
    pub command: String,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub dropped_bytes: u64,
    pub diagnostics: Vec<Diagnostic>,
    /// Without secrets and cut. Empty when it says no more than the
    /// diagnostics do.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// Files its `fix` command formatted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed: Vec<String>,
    /// Of the failure that only `output` tells.
    #[serde(default)]
    pub origin: Origin,
    /// `output` has a failure that is not among the diagnostics.
    #[serde(default)]
    pub unexplained: bool,
}

impl CheckResult {
    pub fn new(check: &Check, outcome: Outcome) -> Self {
        Self {
            check_id: check.id.clone(),
            kind: check.kind,
            outcome,
            required: check.required,
            command: check.command(),
            exit_code: None,
            duration_ms: 0,
            dropped_bytes: 0,
            diagnostics: Vec::new(),
            output: String::new(),
            fixed: Vec::new(),
            origin: Origin::Unknown,
            unexplained: false,
        }
    }

    pub fn because(check: &Check, outcome: Outcome, why: impl Into<String>) -> Self {
        Self {
            output: plain(&why.into()),
            ..Self::new(check, outcome)
        }
    }

    /// What identifies its failures, on another source state too: one for
    /// each diagnostic, or one for its output.
    pub fn fingerprints(&self) -> BTreeSet<String> {
        if self.outcome != Outcome::Failed {
            return BTreeSet::new();
        }
        let mut all: BTreeSet<String> = self
            .diagnostics
            .iter()
            .map(|d| d.fingerprint.clone())
            .collect();
        if self.is_unexplained() {
            all.insert(fingerprint(&self.check_id, None, None, &self.output));
        }
        all
    }

    /// How often each of its failures occurs.
    pub fn occurrences(&self) -> BTreeMap<String, u32> {
        let mut all: BTreeMap<String, u32> =
            self.fingerprints().into_iter().map(|f| (f, 1)).collect();
        for diagnostic in &self.diagnostics {
            if let Some(count) = all.get_mut(&diagnostic.fingerprint) {
                *count = diagnostic.count;
            }
        }
        all
    }

    /// Whether some of its failures are to be corrected (VER-49, VER-50).
    pub fn is_attributable(&self, edits: Option<&BTreeSet<String>>) -> bool {
        if self.outcome != Outcome::Failed {
            return false;
        }
        self.failures().any(|d| Report::attributable(d, edits))
            || (self.is_unexplained() && self.origin != Origin::PreExisting)
    }

    /// Whether its output is a failure of its own.
    pub fn is_unexplained(&self) -> bool {
        self.outcome == Outcome::Failed && (self.unexplained || self.failures().next().is_none())
    }

    /// How many problems there are, at least.
    pub fn failure_count(&self) -> usize {
        self.failures().count() + usize::from(self.is_unexplained())
    }

    /// The diagnostics that make it fail: the errors, or everything when a
    /// tool fails on warnings.
    pub fn failures(&self) -> impl Iterator<Item = &Diagnostic> {
        let errors = self
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error);
        let failed = self.outcome == Outcome::Failed;
        // Warnings beside a failure that has no diagnostic are not its cause.
        let all = !errors && !self.unexplained;
        self.diagnostics
            .iter()
            .filter(move |d| failed && (all || d.severity == Severity::Error))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Verified,
    Partial,
    Failed,
    Inconclusive,
    #[default]
    NotRun,
}

impl Verdict {
    /// The exit code of `crustly run` and `crustly verify` (VER-61).
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Verified | Self::Partial | Self::NotRun => 0,
            Self::Failed => 20,
            Self::Inconclusive => 21,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Verified => "✔ Verified",
            Self::Partial => "◐ Partly verified",
            Self::Failed => "✘ Verification FAILED",
            Self::Inconclusive => "? Not conclusive",
            Self::NotRun => "– Not verified",
        }
    }
}

/// A known check that did not run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotRun {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub schema: u32,
    pub verdict: Verdict,
    /// Why, in one line, for the user.
    pub reason: String,
    pub source_state: String,
    pub corrections: u32,
    /// Passes over the selected checks.
    #[serde(default)]
    pub runs: u32,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(rename = "checks")]
    pub results: Vec<CheckResult>,
    pub not_run: Vec<NotRun>,
    pub review_flags: Vec<String>,
    /// The flags the user accepted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted_flags: Vec<String>,
    /// Other things worth knowing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// What no check can settle: files changed while they ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// The user stopped the checks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cancelled: bool,
    /// Files changed by the request.
    #[serde(default)]
    pub changed: Vec<String>,
}

impl Default for Report {
    fn default() -> Self {
        Self {
            schema: 1,
            verdict: Verdict::NotRun,
            reason: String::new(),
            source_state: String::new(),
            corrections: 0,
            runs: 0,
            duration_ms: 0,
            results: Vec::new(),
            not_run: Vec::new(),
            review_flags: Vec::new(),
            accepted_flags: Vec::new(),
            notes: Vec::new(),
            open: None,
            cancelled: false,
            changed: Vec::new(),
        }
    }
}

impl Report {
    pub fn not_run(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            ..Default::default()
        }
    }

    /// Set the verdict (§9.5): the first case that applies. `stopped` says
    /// why corrections ended, when they did without success.
    pub fn conclude(&mut self, stopped: Option<&str>) {
        let ids = |wanted: &dyn Fn(&CheckResult) -> bool| -> Vec<String> {
            let found = self.results.iter().filter(|r| wanted(r));
            found.map(|r| r.check_id.clone()).collect()
        };
        let failed = ids(&|r| r.required && r.outcome == Outcome::Failed);
        let unknown: Vec<String> = self
            .results
            .iter()
            .filter(|r| r.required && !matches!(r.outcome, Outcome::Passed | Outcome::Failed))
            .map(|r| format!("{} {}", r.check_id, r.outcome.as_str()))
            .collect();
        let optional = ids(&|r| r.outcome != Outcome::Passed);
        let (verdict, reason) = if !failed.is_empty() {
            let why = match stopped {
                Some(why) => format!("{}: {why}", failed.join(", ")),
                None => format!("{} failed", failed.join(", ")),
            };
            (Verdict::Failed, why)
        } else if let Some(open) = &self.open {
            (Verdict::Inconclusive, open.clone())
        } else if !unknown.is_empty() {
            (Verdict::Inconclusive, unknown.join(", "))
        } else if !self.review_flags.is_empty() {
            let why = format!(
                "the checks pass, but a correction needs your review: {}",
                self.review_flags.join(", ")
            );
            (Verdict::Inconclusive, why)
        } else if self.results.is_empty() {
            let why = match self.reason.is_empty() {
                true => "no check was selected".to_string(),
                false => self.reason.clone(),
            };
            (Verdict::NotRun, why)
        } else if !optional.is_empty() {
            let why = format!("optional checks did not pass: {}", optional.join(", "));
            (Verdict::Partial, why)
        } else {
            (Verdict::Verified, ids(&|_| true).join(", "))
        };
        self.verdict = verdict;
        self.reason = reason;
    }

    /// The user looked at the flagged changes and accepts them.
    pub fn accept_flags(&mut self) {
        self.accepted_flags.append(&mut self.review_flags);
        self.conclude(None);
    }

    /// Whether the problem should be corrected: it is new, or it may be and
    /// is in a file of `edits` (VER-49). Without `edits`, every problem that
    /// is not known to be old.
    pub fn attributable(diagnostic: &Diagnostic, edits: Option<&BTreeSet<String>>) -> bool {
        match diagnostic.origin {
            Origin::New => true,
            Origin::PreExisting => false,
            Origin::Unknown => match (&diagnostic.file, edits) {
                (Some(file), Some(edits)) => edits.contains(file),
                _ => true,
            },
        }
    }

    /// The verdict in one line. "Verified" never stands alone (VER-53).
    pub fn headline(&self) -> String {
        let mut line = format!("{}: {}", self.verdict.title(), self.reason);
        if self.corrections > 0 {
            let s = if self.corrections == 1 { "" } else { "s" };
            line.push_str(&format!(" · {} correction{s}", self.corrections));
        }
        if self.runs > 1 {
            line.push_str(&format!(" · {} runs", self.runs));
        }
        if self.duration_ms >= 1_000 {
            line.push_str(&format!(" · {}", seconds(self.duration_ms)));
        }
        if !self.not_run.is_empty() {
            let ids: Vec<&str> = self.not_run.iter().map(|n| n.id.as_str()).collect();
            line.push_str(&format!(". Not run: {}", ids.join(", ")));
        }
        line
    }
}

/// `1.2s`, `1m52s`.
pub fn seconds(ms: u64) -> String {
    match ms / 1_000 {
        s if s >= 60 => format!("{}m{:02}s", s / 60, s % 60),
        _ => format!("{:.1}s", ms as f64 / 1_000.0),
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            f.write_str(file)?;
            if let Some(line) = self.line {
                write!(f, ":{line}")?;
            }
            f.write_str(": ")?;
        }
        if let Some(code) = &self.code {
            write!(f, "{code}: ")?;
        }
        f.write_str(self.message.lines().next().unwrap_or_default())
    }
}

/// The verdict and its details, as shown under an answer.
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // It names commands and files of the repository: no terminal
        // sequence gets through.
        let mut text = String::new();
        self.write(&mut text)?;
        f.write_str(&plain(&text))
    }
}

impl Report {
    fn write(&self, f: &mut String) -> fmt::Result {
        use fmt::Write as _;
        const SHOWN: usize = 5;
        write!(f, "{}", self.headline())?;
        for result in self.results.iter().filter(|r| r.outcome != Outcome::Passed) {
            write!(
                f,
                "\n  {} {} {}",
                result.outcome.mark(),
                result.check_id,
                result.outcome.as_str()
            )?;
            if result.outcome != Outcome::Failed || result.is_unexplained() {
                let mut lines = result.output.lines().rev().filter(|l| !l.trim().is_empty());
                let why = match result.outcome {
                    Outcome::Failed | Outcome::TimedOut => lines.next(),
                    _ => lines.next_back(),
                };
                if let Some(why) = why {
                    let why: String = why.chars().take(200).collect();
                    write!(f, ": {why}")?;
                }
            }
            for diagnostic in result.failures().take(SHOWN) {
                let old = match diagnostic.origin {
                    Origin::PreExisting => " (already there)",
                    _ => "",
                };
                write!(f, "\n      {diagnostic}{old}")?;
            }
            let more = result.failures().count().saturating_sub(SHOWN);
            if more > 0 {
                write!(f, "\n      and {more} more")?;
            }
        }
        for result in self.results.iter().filter(|r| !r.fixed.is_empty()) {
            write!(f, "\n  Formatted: {}", result.fixed.join(", "))?;
        }
        for note in &self.notes {
            write!(f, "\n  {note}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(checks: &[(&str, bool, Outcome)]) -> Report {
        let results = checks.iter().map(|(id, required, outcome)| {
            let mut check = Check::new(*id, Kind::Lint, vec!["x".to_string()]);
            check.required = *required;
            CheckResult::new(&check, *outcome)
        });
        let mut report = Report {
            results: results.collect(),
            ..Default::default()
        };
        report.conclude(None);
        report
    }

    /// AT-11, AT-40.
    #[test]
    fn the_first_case_that_applies_wins() {
        use Outcome::*;
        for (checks, verdict) in [
            (vec![], Verdict::NotRun),
            (vec![("a", true, Passed)], Verdict::Verified),
            (vec![("a", false, Passed)], Verdict::Verified),
            (
                vec![("a", true, Passed), ("b", false, Failed)],
                Verdict::Partial,
            ),
            (
                vec![("a", true, Passed), ("b", false, Unavailable)],
                Verdict::Partial,
            ),
            (vec![("a", true, Unavailable)], Verdict::Inconclusive),
            (vec![("a", true, TimedOut)], Verdict::Inconclusive),
            (vec![("a", true, Refused)], Verdict::Inconclusive),
            (
                vec![("a", false, Failed), ("b", true, Blocked)],
                Verdict::Inconclusive,
            ),
            (
                vec![("a", true, Refused), ("b", true, Failed)],
                Verdict::Failed,
            ),
        ] {
            assert_eq!(report(&checks).verdict, verdict, "{checks:?}");
        }
    }

    /// A failure that only the output tells is not blamed on old warnings.
    #[test]
    fn an_unexplained_failure_counts_beside_warnings() {
        let mut result = report(&[("build", true, Outcome::Failed)])
            .results
            .remove(0);
        result.output = "build.rs panicked".into();
        result.unexplained = true;
        result.diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: None,
            message: "unused".into(),
            file: Some("old.rs".into()),
            line: None,
            column: None,
            suggestion: None,
            fingerprint: "w".into(),
            origin: Origin::Unknown,
            count: 1,
            also: Vec::new(),
        });
        let edits = BTreeSet::from(["build.rs".to_string()]);
        assert!(result.is_attributable(Some(&edits)));
        assert_eq!(
            (result.failure_count(), result.fingerprints().len()),
            (1, 2)
        );
        result.diagnostics[0].severity = Severity::Error;
        assert!(result.is_attributable(Some(&edits)));
        assert_eq!(result.failure_count(), 2);
        result.origin = Origin::PreExisting;
        assert!(!result.is_attributable(Some(&edits)));
    }

    #[test]
    fn flags_wait_for_the_user() {
        let mut report = report(&[("a", true, Outcome::Passed)]);
        report.review_flags = vec!["suppression: a.rs".into()];
        report.conclude(None);
        assert_eq!(report.verdict, Verdict::Inconclusive);
        report.accept_flags();
        assert_eq!(report.verdict, Verdict::Verified);
        assert_eq!(report.accepted_flags.len(), 1);
    }

    #[test]
    fn verified_names_what_ran_and_what_did_not() {
        let mut report = report(&[("format", true, Outcome::Passed)]);
        report.not_run.push(NotRun {
            id: "tests".into(),
            reason: "manual".into(),
        });
        assert_eq!(report.to_string(), "✔ Verified: format. Not run: tests");
    }

    #[test]
    fn the_json_is_the_documented_one() {
        let json = serde_json::to_value(report(&[("clippy", true, Outcome::TimedOut)])).unwrap();
        assert_eq!(json["schema"], 1);
        assert_eq!(json["verdict"], "inconclusive");
        assert_eq!(json["checks"][0]["id"], "clippy");
        assert_eq!(json["checks"][0]["kind"], "lint");
        assert_eq!(json["checks"][0]["outcome"], "timed_out");
        for key in [
            "reason",
            "source_state",
            "corrections",
            "not_run",
            "review_flags",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
    }
}

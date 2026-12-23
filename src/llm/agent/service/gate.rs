//! The verification gate: the step between the model's final answer and the
//! user (docs/verification-engine.md §4.1).
//!
//! [`Verifier`] is what a session keeps: the engine, who may run which
//! check, the last report. [`RunGate`] is what one request keeps: the files
//! it changed, and the corrections it has made. The verdict is written here,
//! from what the engine found; no model and no tool can set it (VER-54).

use crate::config::{BaselineMode, PlanTaskChecks, VerificationConfig};
use crate::db::repository::VerificationRepository;
use crate::llm::agent::authorization::{gate_check, CheckTrust, Gate};
use crate::llm::agent::context::token_count;
use crate::llm::agent::edit_set::recorder::{Recording, TaskRecorder, Writes};
use crate::llm::agent::middleware::{has_mutating_capability, ToolCallRecord, ToolCallView};
use crate::llm::tools::file_read_cache::FileFingerprint;
use crate::llm::tools::sandbox::resolve_in;
use crate::llm::tools::{FileReadCache, LastChecks, ToolRegistry};
use crate::memory::project;
use crate::verification::attempts::{Attempts, Next};
use crate::verification::engine::{
    select, Authorizer, Cancelled, Event, Fix, Pass, Request, Scope, Watcher,
};
use crate::verification::feedback::Feedback;
use crate::verification::flags::Before;
use crate::verification::output::Secrets;
use crate::verification::{Check, Checks, Engine, Outcome, Report, Verdict};
use async_trait::async_trait;
use std::collections::{BTreeSet, HashMap};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// The checks a user is asked about, all at once (VER-33).
#[derive(Debug, Clone)]
pub struct TrustRequest {
    pub root: PathBuf,
    pub checks: Vec<Check>,
}

/// What trusting a check means (§7.4).
pub const TRUST_WARNING: &str = "These commands run the project's own code - build scripts and \
     tests too, also what the model just wrote - with your rights and with network access.";

impl TrustRequest {
    /// What the user has to know, one line for each part of a check.
    pub fn describe(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for check in &self.checks {
            lines.push(format!("{} ({})", check.id, check.kind.as_str()));
            lines.extend(check.commands().iter().map(|c| format!("  $ {c}")));
            if check.cwd != "." {
                lines.push(format!("  in {}", check.cwd));
            }
            if !check.env.is_empty() {
                let env: Vec<String> = check.env.iter().map(|(k, v)| format!("{k}={v}")).collect();
                lines.push(format!("  with {}", env.join(" ")));
            }
            if !check.writes.is_empty() {
                lines.push(format!("  writes {}", check.writes.join(", ")));
            }
            let mut from = check.source.clone();
            for file in check.definition(&self.root).keys() {
                from.push_str(&format!(", runs {file}"));
            }
            lines.push(format!("  from {from}"));
        }
        // The repository wrote these: no terminal sequence gets through.
        let clean = |line: &String| crate::verification::output::plain(line).replace('\n', "⏎");
        lines.iter().map(clean).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustAnswer {
    /// For this request.
    Once,
    Project,
    /// Not in this session.
    No,
    /// Nobody answered: the question went away.
    Unanswered,
}

/// Asks the user.
pub type TrustCallback =
    Arc<dyn Fn(TrustRequest) -> Pin<Box<dyn Future<Output = TrustAnswer> + Send>> + Send + Sync>;

/// How a check stands, for `verify status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trust {
    Trusted,
    /// Its program is on the user's `allow_bash`.
    AllowBash,
    NotTrusted,
    Denied(String),
}

#[derive(Debug, Clone)]
pub struct Status {
    pub root: PathBuf,
    pub report: Option<Report>,
    /// The files changed since the report (VER-9).
    pub stale: bool,
    pub checks: Vec<(Check, Trust)>,
    pub unusable: Vec<(String, String)>,
    pub error: Option<String>,
}

/// Verification for one worktree, for the length of a session. Sub-agents
/// share their parent's.
pub struct Verifier {
    config: VerificationConfig,
    engine: Engine,
    /// Trust is per repository, whichever worktree.
    project: String,
    worktree: String,
    store: VerificationRepository,
    registry: Arc<ToolRegistry>,
    callback: Option<TrustCallback>,
    /// `--trust-verification`.
    trust_all: bool,
    watcher: Option<Arc<dyn Watcher>>,
    /// Checks the user does not want in this session, by hash.
    declined: Mutex<BTreeSet<String>>,
    /// One question at a time.
    asking: tokio::sync::Mutex<()>,
    last: Mutex<Option<Report>>,
    /// Sub-agents at work that may edit files (VER-58).
    editors: AtomicUsize,
}

/// What a [`Verifier`] is made of.
pub struct VerifierParts {
    pub config: VerificationConfig,
    pub working_directory: PathBuf,
    pub store: VerificationRepository,
    pub registry: Arc<ToolRegistry>,
    pub callback: Option<TrustCallback>,
    pub trust_all: bool,
    pub watcher: Option<Arc<dyn Watcher>>,
    /// Names of variables with keys, kept from the checks.
    pub key_variables: Vec<String>,
    /// Variables the checks get: they find Crustly's `git` first (GIT-70).
    pub env: HashMap<String, String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Verifier {
    pub fn new(parts: VerifierParts) -> Self {
        let directory = resolve_in(".", &parts.working_directory);
        let root = crate::project::root::find_root(&directory, None).unwrap_or(directory);
        // Spelled as `resolve_in` spells what the tools name: without the
        // `\\?\` that `find_root` gives on Windows.
        let root = resolve_in(".", &root);
        Self {
            project: project::identify(&root).id,
            worktree: project::id_for_root(&root),
            engine: Engine::new(root, Secrets::from_env(parts.key_variables)).with_env(parts.env),
            config: parts.config,
            store: parts.store,
            registry: parts.registry,
            callback: parts.callback,
            trust_all: parts.trust_all,
            watcher: parts.watcher,
            declined: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
            last: Mutex::default(),
            editors: AtomicUsize::new(0),
        }
    }

    pub fn root(&self) -> &Path {
        self.engine.root()
    }

    pub fn config(&self) -> &VerificationConfig {
        &self.config
    }

    /// The project's checks, read again each time: they can change.
    pub fn checks(&self) -> Checks {
        let command = match (&self.config.command, &self.config.project_command) {
            (Some(command), _) => Some((command.as_str(), "your configuration")),
            (None, Some(command)) => Some((command.as_str(), "the repository's configuration")),
            _ => None,
        };
        Checks::load(self.root(), command)
    }

    fn watcher(&self) -> &dyn Watcher {
        match &self.watcher {
            Some(watcher) => watcher.as_ref(),
            None => &(),
        }
    }

    /// Why the policy does not let `check` run, evaluated as for `bash`.
    fn denial(&self, check: &Check) -> Option<String> {
        check.commands().iter().find_map(|command| {
            let input = serde_json::json!({ "command": command });
            self.registry.denial("bash", &input, self.root())
        })
    }

    /// Whether the user's own `allow_bash` vouches for all it runs. Added
    /// variables can change what a command does, and are not in it.
    fn on_allow_bash(&self, check: &Check) -> bool {
        check.env.is_empty()
            && check.commands().iter().all(|command| {
                let input = serde_json::json!({ "command": command });
                self.registry.is_trusted("bash", &input)
            })
    }

    async fn is_stored(&self, hash: &str) -> bool {
        match self.store.is_trusted(&self.project, hash).await {
            Ok(trusted) => trusted,
            Err(e) => {
                tracing::warn!("Could not read the trusted checks: {e:#}");
                false
            }
        }
    }

    async fn trust_of(&self, check: &Check) -> Trust {
        if let Some(why) = self.denial(check) {
            Trust::Denied(why)
        } else if self.is_stored(&check.hash(self.root())).await {
            Trust::Trusted
        } else if self.on_allow_bash(check) {
            Trust::AllowBash
        } else {
            Trust::NotTrusted
        }
    }

    /// Trust `checks` in this project, after the user said so.
    pub async fn trust(&self, checks: &[Check]) -> anyhow::Result<()> {
        for check in checks {
            let hash = check.hash(self.root());
            let label = check.command();
            self.store.trust(&self.project, &hash, &label).await?;
            lock(&self.declined).remove(&hash);
        }
        Ok(())
    }

    /// Trust none of this project's checks any more.
    pub async fn withdraw_trust(&self) -> anyhow::Result<u64> {
        self.store.withdraw(&self.project).await
    }

    pub async fn status(&self) -> Status {
        let checks = self.checks();
        let mut all = Vec::new();
        for check in checks.all {
            let trust = self.trust_of(&check).await;
            all.push((check, trust));
        }
        let report = self.last_report().await;
        let stale = match &report {
            Some(report) if !report.source_state.is_empty() => {
                let changed = report.changed.iter().cloned().collect();
                self.engine.state(&changed).await.id() != report.source_state
            }
            _ => false,
        };
        Status {
            root: self.root().to_path_buf(),
            report,
            stale,
            checks: all,
            unusable: checks.unusable,
            error: checks.error,
        }
    }

    /// The last report on this worktree, also of an earlier session.
    pub async fn last_report(&self) -> Option<Report> {
        if let Some(report) = lock(&self.last).clone() {
            return Some(report);
        }
        let text = self.store.last_report(&self.worktree).await.ok()??;
        serde_json::from_str(&text).ok()
    }

    /// The last report, if it is about the files as they are now.
    pub async fn current_report(&self) -> Option<Report> {
        let report = self.last_report().await?;
        let changed = report.changed.iter().cloned().collect();
        let known = !report.source_state.is_empty();
        (known && self.engine.state(&changed).await.id() == report.source_state).then_some(report)
    }

    async fn keep(&self, report: &Report) {
        *lock(&self.last) = Some(report.clone());
        let text = serde_json::to_string(report).unwrap_or_default();
        if let Err(e) = self.store.save_report(&self.worktree, &text).await {
            tracing::warn!("Could not store the verification report: {e:#}");
        }
    }

    /// The user looked at the flagged changes of the last report and accepts
    /// them (VER-51). `None` when there is nothing to accept.
    pub async fn accept_flags(&self) -> Option<Report> {
        let mut report = self.last_report().await?;
        if report.review_flags.is_empty() {
            return None;
        }
        report.accept_flags();
        self.keep(&report).await;
        Some(report)
    }

    /// Put back what a formatter changed outside a request (VER-29).
    pub fn restore(&self) -> std::io::Result<Option<(Vec<String>, Vec<String>)>> {
        crate::verification::restore::restore(self.root())
    }

    /// Counts a sub-agent that may edit files while it is held.
    pub(crate) fn editor(self: &Arc<Self>) -> Editor {
        self.editors.fetch_add(1, Ordering::SeqCst);
        Editor(self.clone())
    }
}

impl std::fmt::Debug for Verifier {
    /// Without the last report: output of checks must not reach a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Verifier").finish_non_exhaustive()
    }
}

#[async_trait]
impl LastChecks for Verifier {
    async fn describe(&self, max: usize) -> String {
        let Some(report) = self.last_report().await else {
            let how = match self.checks().all.is_empty() {
                true => "This project has no checks; the user can add some with /verify init.",
                false => "The user can run them with /verify.",
            };
            return format!("No check result is recorded for this project. {how}");
        };
        let freshness = if report.source_state.is_empty() {
            "Whether files changed since is unknown."
        } else {
            let changed = report.changed.iter().cloned().collect();
            match self.engine.state(&changed).await.id() == report.source_state {
                true => "The files have not changed since.",
                false => "The files CHANGED since: this result may be out of date.",
            }
        };
        let mut text = format!("Last checks: {report}\n{freshness}");
        for result in &report.results {
            let code = result.exit_code.map(|c| format!(", exit code {c}"));
            text.push_str(&format!(
                "\n\n{}: `{}` {}{}",
                result.check_id,
                result.command,
                result.outcome.as_str(),
                code.unwrap_or_default()
            ));
            if result.outcome != Outcome::Passed && !result.output.is_empty() {
                text.push_str(&format!("\n{}", result.output));
            }
        }
        if text.len() > max {
            const CUT: &str = "\n[... cut to fit]";
            let kept = max.saturating_sub(CUT.len());
            text.truncate(crate::utils::truncate_at_char_boundary(&text, kept).len());
            text.push_str(CUT);
        }
        text
    }
}

pub(crate) struct Editor(Arc<Verifier>);

impl Drop for Editor {
    fn drop(&mut self) {
        self.0.editors.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Which checks end a request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum GateMode {
    /// The automatic ones, with corrections as configured.
    #[default]
    Full,
    /// Format, lint and type checks, also with corrections.
    Fast,
    /// None, for the reason given. The changed files are still noted.
    Off(&'static str),
}

impl From<PlanTaskChecks> for GateMode {
    fn from(checks: PlanTaskChecks) -> Self {
        match checks {
            PlanTaskChecks::Off => Self::Off("plan tasks are not checked"),
            PlanTaskChecks::Fast => Self::Fast,
            PlanTaskChecks::Full => Self::Full,
        }
    }
}

/// Answers the engine for one request.
struct Permission<'a> {
    verifier: &'a Verifier,
    /// Checks allowed for this request, by hash.
    once: &'a Mutex<BTreeSet<String>>,
}

#[async_trait]
impl Authorizer for Permission<'_> {
    async fn authorize(&self, root: &Path, checks: &[Check]) -> Vec<Result<(), String>> {
        const DECLINED: &str = "you chose not to run it in this session";
        let verifier = self.verifier;
        let _one = verifier.asking.lock().await;
        let mut answers = Vec::new();
        let mut unknown: Vec<(usize, String)> = Vec::new();
        for (index, check) in checks.iter().enumerate() {
            if let Some(why) = verifier.denial(check) {
                answers.push(Err(format!("your [security] policy denies it: {why}")));
                continue;
            }
            let hash = check.hash(root);
            let trust = CheckTrust {
                stored: verifier.is_stored(&hash).await,
                this_run: verifier.trust_all || lock(self.once).contains(&hash),
                allow_bash: verifier.on_allow_bash(check),
            };
            answers.push(match gate_check(trust) {
                Gate::Run => Ok(()),
                Gate::Ask if lock(&verifier.declined).contains(&hash) => Err(DECLINED.to_string()),
                Gate::Ask => {
                    unknown.push((index, hash));
                    Err("it is not trusted; see `crustly verify trust`, or \
                         --trust-verification for one run"
                        .to_string())
                }
            });
        }
        let Some(ask) = verifier.callback.as_ref().filter(|_| !unknown.is_empty()) else {
            return answers;
        };
        let asked: Vec<Check> = unknown.iter().map(|(i, _)| checks[*i].clone()).collect();
        let answer = ask(TrustRequest {
            root: root.to_path_buf(),
            checks: asked.clone(),
        })
        .await;
        for ((index, hash), check) in unknown.into_iter().zip(&asked) {
            answers[index] = if answer == TrustAnswer::No {
                lock(&verifier.declined).insert(hash);
                Err(DECLINED.to_string())
            } else if answer == TrustAnswer::Unanswered {
                Err("the question whether to run it was not answered".to_string())
            } else if check.hash(root) != hash {
                Err("it changed while you were asked".to_string())
            } else {
                if answer == TrustAnswer::Project {
                    if let Err(e) = verifier.trust(std::slice::from_ref(check)).await {
                        tracing::warn!("Could not store the trust in {}: {e:#}", check.id);
                    }
                }
                // Also after `Project`, in case it was not stored.
                lock(self.once).insert(hash);
                Ok(())
            };
        }
        answers
    }
}

/// What the gate decided.
pub(crate) enum Step {
    /// The request is over. `None` when there is nothing to say: it could
    /// not change files.
    Accept(Option<Box<Report>>),
    /// Send this to the model.
    Correct(String),
}

/// What the gate has to know of the model for its message.
#[derive(Debug, Clone, Default)]
pub(crate) struct ModelView {
    pub window: usize,
    /// The user's request, when the conversation no longer has it (VER-45).
    pub lost_request: Option<String>,
}

/// Verification of one request.
pub(crate) struct RunGate {
    verifier: Arc<Verifier>,
    mode: GateMode,
    /// Checks asked for by themselves: no request to attribute problems to.
    on_demand: Option<Scope>,
    fix: Fix,
    once: Mutex<BTreeSet<String>>,
    working_directory: PathBuf,
    /// As it was before the first tool that could change files.
    start: Option<Before>,
    edits: BTreeSet<String>,
    /// The state before the tools that are running, when only comparing
    /// tells what they change.
    round: Option<crate::verification::SourceState>,
    /// A sub-agent was started: it can still be at work.
    used_agents: bool,
    attempts: Attempts,
    may_correct: bool,
    /// As it was when the first correction was asked for.
    corrected: Option<Before>,
    /// The user refused an edit of a correction.
    refused: bool,
    runs: u32,
    spent: Duration,
    /// Records what a check's `fix` writes, so that it can be undone and
    /// committed with the rest.
    recorder: Option<Arc<TaskRecorder>>,
}

/// Tools that name the one file they write.
const NAMES_ITS_FILE: &[&str] = &["write_file", "edit_file"];

fn may_change_files(call: &ToolCallView) -> bool {
    has_mutating_capability(&call.capabilities) || call.name.starts_with("mcp__")
}

impl RunGate {
    pub fn new(verifier: Arc<Verifier>, mode: GateMode, working_directory: PathBuf) -> Self {
        let config = verifier.config();
        Self {
            mode,
            on_demand: None,
            fix: Fix::Edited,
            once: Mutex::default(),
            working_directory,
            start: None,
            edits: BTreeSet::new(),
            round: None,
            used_agents: false,
            may_correct: config.auto_correct,
            attempts: Attempts::new(config.max_corrections),
            corrected: None,
            refused: false,
            runs: 0,
            spent: Duration::ZERO,
            recorder: None,
            verifier,
        }
    }

    pub fn with_recorder(mut self, recorder: Option<Arc<TaskRecorder>>) -> Self {
        self.recorder = recorder;
        self
    }

    /// For checks the user asked for. With `edits`, for those files (the end
    /// of a plan).
    pub fn on_demand(
        verifier: Arc<Verifier>,
        scope: Scope,
        edits: Option<BTreeSet<String>>,
        correct: bool,
    ) -> Self {
        let directory = verifier.root().to_path_buf();
        let mut gate = Self::new(verifier, GateMode::Full, directory);
        gate.fix = match (&edits, correct) {
            (Some(_), _) => Fix::Edited,
            (None, true) => Fix::Listed,
            (None, false) => Fix::Never,
        };
        match edits {
            Some(edits) => gate.edits = edits,
            None => gate.on_demand = Some(scope),
        }
        gate.may_correct = correct;
        gate
    }

    /// Correct whatever the configuration says, at most `max` times.
    pub fn with_corrections(mut self, max: u32) -> Self {
        self.may_correct = max > 0;
        self.attempts = Attempts::new(max);
        self
    }

    pub fn edited(&self) -> Vec<String> {
        self.edits.iter().cloned().collect()
    }

    async fn snapshot(&self, state: crate::verification::SourceState, checks: &[Check]) -> Before {
        let (root, checks) = (self.verifier.root().to_path_buf(), checks.to_vec());
        tokio::task::spawn_blocking(move || Before::take(&root, state, &checks))
            .await
            .unwrap_or_default()
    }

    /// Note the state before anything changes (VER-48).
    pub async fn begin(&mut self, cancel: &CancellationToken) -> Result<(), Cancelled> {
        // Not once failures are being corrected: that state has them.
        if self.start.is_some() || self.corrected.is_some() {
            return Ok(());
        }
        let verifier = self.verifier.clone();
        let state = verifier.engine.state(&self.edits).await;
        let checks = verifier.checks();
        let eager = verifier.config.baseline == BaselineMode::Eager
            && !matches!(self.mode, GateMode::Off(_));
        let (selected, _) = select(&checks, &self.scope(), None);
        if eager && !verifier.engine.knows(&selected, &state) {
            let pass = self.run(&selected, Fix::Never, cancel).await?;
            self.spent += pass.duration;
        }
        self.start = Some(self.snapshot(state, &checks.all).await);
        Ok(())
    }

    /// Before the tools of a round run.
    pub async fn before_tools(
        &mut self,
        calls: &[ToolCallView],
        cancel: &CancellationToken,
    ) -> Result<(), Cancelled> {
        self.round = None;
        if !calls.iter().any(may_change_files) {
            return Ok(());
        }
        self.begin(cancel).await?;
        self.used_agents |= calls.iter().any(|c| c.name == "agent");
        let opaque =
            |c: &ToolCallView| may_change_files(c) && !NAMES_ITS_FILE.contains(&c.name.as_str());
        if calls.iter().any(opaque) {
            self.round = Some(self.verifier.engine.state(&self.edits).await);
        }
        Ok(())
    }

    /// After they ran: what they changed (VER-7).
    pub async fn after_tools(&mut self, records: &[ToolCallRecord]) {
        for record in records {
            let names_file = NAMES_ITS_FILE.contains(&record.name.as_str());
            if names_file && record.success {
                let path = ["path", "file_path"]
                    .iter()
                    .find_map(|k| record.input.get(*k).and_then(|v| v.as_str()));
                if let Some(path) = path {
                    let path = resolve_in(path, &self.working_directory);
                    self.edits.extend(self.relative(&path));
                }
            }
            if self.corrected.is_some() && record.denied {
                self.refused |= names_file || record.name == "apply_patch";
            }
        }
        if let Some(before) = self.round.take() {
            let now = self.verifier.engine.state(&self.edits).await;
            self.edits.extend(now.changes_since(&before));
        }
    }

    /// `path` as the engine names it. `None` outside the project.
    fn relative(&self, path: &Path) -> Option<String> {
        let root = self.verifier.root();
        let inside = path.strip_prefix(root).ok()?;
        Some(inside.to_string_lossy().replace('\\', "/"))
    }

    /// Before a sub-run edits files with tools this gate does not see: what
    /// it changes is then found by comparing.
    pub async fn watch(&mut self) {
        self.round = Some(self.verifier.engine.state(&self.edits).await);
    }

    /// The report when the user stopped the checks.
    pub fn cancelled(&self) -> Report {
        let mut report = Report {
            changed: self.edited(),
            corrections: self.attempts.made(),
            runs: self.runs,
            cancelled: true,
            open: Some("the checks were cancelled".to_string()),
            ..Default::default()
        };
        report.conclude(None);
        report
    }

    /// A correction left no check that can run. That settles nothing: some
    /// failed before it.
    async fn without_checks(&mut self, mut report: Report, all: &[Check], why: &str) -> Report {
        let state = self.verifier.engine.state(&self.edits).await;
        report.source_state = state.id();
        report.runs = self.runs;
        let now = self.snapshot(state, all).await;
        if let Some(before) = &self.corrected {
            report.review_flags = before.flags(&now);
        }
        let mut open = format!("checks failed, and after the correction none can run: {why}");
        if !report.review_flags.is_empty() {
            open.push_str(&format!(" ({})", report.review_flags.join(", ")));
        }
        report.open = Some(open);
        report.conclude(None);
        self.verifier.keep(&report).await;
        report
    }

    /// Files changed by other means than the tools of this run.
    pub fn add_edits(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        for file in files {
            self.edits.extend(self.relative(&file));
        }
    }

    fn scope(&self) -> Scope {
        match (&self.on_demand, &self.mode) {
            (Some(scope), _) => scope.clone(),
            (None, GateMode::Fast) => Scope::Fast,
            _ => Scope::Full,
        }
    }

    async fn run(
        &self,
        checks: &[Check],
        fix: Fix,
        cancel: &CancellationToken,
    ) -> Result<Pass, Cancelled> {
        let total = Duration::from_secs(self.verifier.config.max_total_secs);
        let request = Request {
            checks,
            edits: self.on_demand.is_none().then_some(&self.edits),
            start: self.start.as_ref().map(Before::state),
            fix,
            limit: total.saturating_sub(self.spent),
            cancel,
            authorizer: &Permission {
                verifier: &self.verifier,
                once: &self.once,
            },
            watcher: self.verifier.watcher(),
        };
        self.verifier.engine.run(&request).await
    }

    /// Check what the request leaves behind. `ended` says why there is no
    /// correction any more, when the request has reached a limit.
    pub async fn check(
        &mut self,
        ended: Option<&str>,
        model: &ModelView,
        read_cache: Option<&FileReadCache>,
        cancel: &CancellationToken,
    ) -> Result<Step, Cancelled> {
        let verifier = self.verifier.clone();
        if self.used_agents {
            if let Some(start) = &self.start {
                let now = verifier.engine.state(&self.edits).await;
                self.edits.extend(now.changes_since(start.state()));
            }
        }
        let mut report = Report {
            changed: self.edited(),
            corrections: self.attempts.made(),
            ..Default::default()
        };
        let nothing = self.on_demand.is_none() && self.edits.is_empty();
        let left_to_parent =
            self.mode == GateMode::Fast && verifier.editors.load(Ordering::SeqCst) > 1;
        let checks = verifier.checks();
        let skip = match (&self.mode, &checks.error) {
            _ if nothing => Some("nothing changed".to_string()),
            (GateMode::Off(why), _) => Some(why.to_string()),
            _ if left_to_parent => Some("left to the parent: others are still editing".to_string()),
            (_, Some(error)) => Some(error.clone()),
            _ => None,
        };
        if let (Some(_), Some(error)) = (&self.corrected, &checks.error) {
            let report = self.without_checks(report, &checks.all, error).await;
            return Ok(Step::Accept(Some(Box::new(report))));
        }
        if let Some(why) = skip {
            report.reason = why;
            // Nothing new to say about the files: the last report stays.
            return Ok(Step::Accept(Some(Box::new(report))));
        }

        let edits = self.on_demand.is_none().then(|| self.edits.clone());
        let (selected, not_run) = select(&checks, &self.scope(), edits.as_ref());
        report.not_run = not_run;
        if selected.is_empty() {
            report.reason = match (checks.all.is_empty(), checks.unusable.first()) {
                (true, Some((command, why))) => format!("{command} is not used: {why}"),
                (true, None) => "this project has no checks; `/verify init` proposes some".into(),
                (false, _) => "no check fits these changes".into(),
            };
            if self.corrected.is_some() {
                let why = report.reason.clone();
                let report = self.without_checks(report, &checks.all, &why).await;
                return Ok(Step::Accept(Some(Box::new(report))));
            }
            report.source_state = verifier.engine.state(&self.edits).await.id();
            verifier.keep(&report).await;
            return Ok(Step::Accept(Some(Box::new(report))));
        }

        let (recording, fix) = self.record(&selected).await;
        let pass = self.run(&selected, fix, cancel).await;
        if let Some(recording) = recording {
            report.notes.extend(recording.finish().await);
        }
        let pass = pass?;
        self.runs += 1;
        self.spent += pass.duration;
        self.note_written(&pass, read_cache);
        report.changed = self.edited();
        report.source_state = pass.state.id();
        report.runs = self.runs;
        report.duration_ms = u64::try_from(self.spent.as_millis()).unwrap_or(u64::MAX);
        report.not_run.extend(pass.not_run);
        // What was skipped because of it is not known, whichever check it was.
        report.open = pass.open.or_else(|| pass.stop.clone());
        report.results = pass.results;
        if pass.state.truncated {
            report.notes.push(
                "the project is too large to list: only the changed files were followed".into(),
            );
        }
        if pass.state.partial {
            report.notes.push(
                "without git, changes that commands made in directories named build, dist or \
                 target are not seen"
                    .into(),
            );
        }
        let now = self.snapshot(pass.state, &checks.all).await;
        if let Some(before) = &self.corrected {
            report.review_flags = before.flags(&now);
        }
        if let Some(start) = &self.start {
            // The user may have asked for these (VER-52).
            let asked = start.flags(self.corrected.as_ref().unwrap_or(&now));
            if !asked.is_empty() {
                report
                    .notes
                    .push(format!("Changed by the request: {}", asked.join(", ")));
            }
        }

        let required = || report.results.iter().filter(|r| r.required);
        let failed = || required().filter(|r| r.outcome == Outcome::Failed);
        let known = |r: &&crate::verification::CheckResult| {
            matches!(
                r.outcome,
                Outcome::TimedOut | Outcome::Unavailable | Outcome::Refused
            )
        };
        let stopped: Option<String> = if failed().next().is_none() {
            None
        } else if let Some(stop) = &pass.stop {
            Some(stop.clone())
        } else if !failed().any(|r| r.is_attributable(edits.as_ref())) {
            let n = failed().map(|r| r.failure_count()).sum::<usize>();
            let s = if n == 1 { " is" } else { "s are" };
            Some(format!(
                "no new failure; {n} problem{s} outside this request's changes"
            ))
        } else if self.refused {
            Some("you refused a change the correction needed".to_string())
        } else if let Some(limit) = ended.filter(|_| self.may_correct) {
            Some(limit.to_string())
        } else if !self.may_correct || report.open.is_some() || required().any(|r| known(&r)) {
            None
        } else {
            let failures = failed().flat_map(|r| r.fingerprints()).collect();
            match self.attempts.next(&report.source_state, &failures) {
                Next::Stop(why) => Some(why),
                Next::Correct(attempt) => {
                    verifier.watcher().on(Event::Correcting {
                        attempt,
                        max: self.attempts.max(),
                    });
                    let root = verifier.root().to_path_buf();
                    let results = std::mem::take(&mut report.results);
                    let reported = self.attempts.reported().clone();
                    let max = self.attempts.max();
                    let budget = verifier.config.max_feedback_tokens.min(model.window / 8);
                    let request = model.lost_request.clone();
                    let secrets = verifier.engine.secrets().clone();
                    // It reads files.
                    let message = tokio::task::spawn_blocking(move || {
                        Feedback {
                            root: &root,
                            results: &results,
                            edits: edits.as_ref(),
                            attempt,
                            max,
                            reported: &reported,
                            request: request.as_deref(),
                            budget,
                            count: &|text| token_count(text) as usize,
                            secrets: &secrets,
                        }
                        .message()
                    })
                    .await
                    .unwrap_or_default();
                    self.corrected.get_or_insert(now);
                    return Ok(Step::Correct(message));
                }
            }
        };
        report.conclude(stopped.as_deref());
        verifier.keep(&report).await;
        tracing::info!(verdict = ?report.verdict, "Verification: {}", report.reason);
        Ok(Step::Accept(Some(Box::new(report))))
    }

    /// Keep the files that the checks may write, and whether they may.
    async fn record(&self, checks: &[Check]) -> (Option<Recording>, Fix) {
        let formats = self.fix != Fix::Never && checks.iter().any(|check| check.fix.is_some());
        let others = checks.iter().any(|check| !check.writes.is_empty());
        let Some(recorder) = self.recorder.as_ref().filter(|_| formats || others) else {
            return (None, self.fix);
        };
        let root = self.verifier.root();
        let writes = if others || self.on_demand.is_some() {
            Writes::Anything {
                git: None,
                tips: BTreeSet::new(),
            }
        } else {
            // A formatter only writes files of the request (VER-28).
            Writes::Files(self.edits.iter().map(|path| root.join(path)).collect())
        };
        match recorder.begin(writes, None).await {
            Ok(recording) => (recording, self.fix),
            Err(e) => {
                tracing::warn!("Nothing is formatted, it could not be undone: {e:#}");
                (None, Fix::Never)
            }
        }
    }

    /// What a formatter wrote is the request's work, and known to it
    /// (VER-28).
    fn note_written(&mut self, pass: &Pass, read_cache: Option<&FileReadCache>) {
        for path in &pass.written {
            let file = self.verifier.root().join(path);
            if let (Some(cache), Ok(metadata)) = (read_cache, std::fs::metadata(&file)) {
                cache.record_edit(&file, FileFingerprint::of(&metadata));
            }
        }
        self.edits.extend(pass.written.iter().cloned());
    }
}

/// The verdict under an answer. `None` when nothing was to be checked.
pub(crate) fn notice(report: &Report) -> Option<String> {
    (report.verdict != Verdict::NotRun || !report.changed.is_empty()).then(|| {
        // A list, so that Markdown keeps the lines apart.
        report.to_string().replace("\n", "  \n")
    })
}

#[cfg(all(test, unix))]
mod tests;

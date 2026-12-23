//! Running the checks: order, blocking, formatters, and whether the files
//! stood still meanwhile (§4, §6).

use super::check::{matches_any, Check};
use super::config::Checks;
use super::diagnostics::{self, Origin, Parser, Place};
use super::output::{plain, tail, Secrets};
use super::report::{CheckResult, NotRun, Outcome};
use super::restore::Saved;
use super::state::{SourceState, StateCache};
use crate::process::{self, End, Finished};
use crate::project::inventory::InventoryOptions;
use crate::project::write;
use async_trait::async_trait;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tokio_util::sync::CancellationToken;

/// Decides which checks may run (§7.1).
#[async_trait]
pub trait Authorizer: Send + Sync {
    /// One answer for each check, with the reason of a refusal. The user is
    /// asked once for all of them (VER-33).
    async fn authorize(&self, root: &Path, checks: &[Check]) -> Vec<Result<(), String>>;
}

/// What happens while checks run.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Another verification of these files is running.
    Waiting,
    Started {
        id: String,
        /// From 1.
        index: usize,
        total: usize,
    },
    Finished(CheckResult),
    /// The model gets the failures: correction `attempt` of `max`.
    Correcting {
        attempt: u32,
        max: u32,
    },
}

pub trait Watcher: Send + Sync {
    fn on(&self, event: Event);
}

/// Nobody watches.
impl Watcher for () {
    fn on(&self, _: Event) {}
}

/// The user stopped the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

/// Which files a formatter may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    Never,
    /// Those of the edit set (§6.3).
    Edited,
    /// All it lists: the user asked for it.
    Listed,
}

/// Which of the known checks to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// The automatic ones.
    Full,
    /// Of those, the cheap ones (VER-14).
    Fast,
    /// All, also the manual ones.
    All,
    /// By id or kind, also the manual ones.
    Named(Vec<String>),
}

/// The checks of `scope` for the changed files, and the others with the
/// reason. `changed` is `None` when no request changed anything: the globs
/// then select nothing out.
pub fn select(
    checks: &Checks,
    scope: &Scope,
    changed: Option<&BTreeSet<String>>,
) -> (Vec<Check>, Vec<NotRun>) {
    let mut selected = Vec::new();
    let mut not_run = Vec::new();
    for check in &checks.all {
        let reason = match scope {
            Scope::Named(names) => {
                let named = |n: &String| *n == check.id || n == check.kind.as_str();
                (!names.iter().any(named)).then_some("not asked for")
            }
            Scope::All => None,
            _ if !check.auto => Some("manual"),
            Scope::Fast if !check.kind.is_fast() => Some("not a fast check"),
            _ if changed.is_some_and(|c| !check.covers(c)) => Some("no changed file matches"),
            _ => None,
        };
        match reason {
            None => selected.push(check.clone()),
            Some(reason) => not_run.push(NotRun {
                id: check.id.clone(),
                reason: reason.to_string(),
            }),
        }
    }
    let unusable = checks.unusable.iter().map(|(id, reason)| NotRun {
        id: id.clone(),
        reason: reason.clone(),
    });
    not_run.extend(unusable);
    (selected, not_run)
}

/// One pass over checks.
pub struct Request<'a> {
    pub checks: &'a [Check],
    /// The files the request changed. `None` when the checks were asked for
    /// by themselves.
    pub edits: Option<&'a BTreeSet<String>>,
    /// The state before the request, to tell old failures (VER-48).
    pub start: Option<&'a SourceState>,
    pub fix: Fix,
    /// What is left of `max_total_secs`.
    pub limit: Duration,
    pub cancel: &'a CancellationToken,
    pub authorizer: &'a dyn Authorizer,
    pub watcher: &'a dyn Watcher,
}

/// What one pass found.
#[derive(Debug, Default)]
pub struct Pass {
    pub results: Vec<CheckResult>,
    pub not_run: Vec<NotRun>,
    /// The files the results are about.
    pub state: SourceState,
    /// Files written by formatters and by checks that say so.
    pub written: BTreeSet<String>,
    /// Files changed while a check ran (VER-8).
    pub open: Option<String>,
    /// Nothing may be corrected: a formatter wrote elsewhere (VER-29).
    pub stop: Option<String>,
    pub duration: Duration,
}

type Baseline = HashMap<(String, String), BTreeMap<String, u32>>;

/// The checks of one worktree. Kept for the session: it remembers contents
/// and results.
pub struct Engine {
    states: Arc<StateCache>,
    secrets: Secrets,
    env: HashMap<String, String>,
    /// The failures of a check on a source state, by the hashes of both.
    baseline: Mutex<Baseline>,
    turn: tokio::sync::Mutex<()>,
}

impl Engine {
    pub fn new(root: PathBuf, secrets: Secrets) -> Self {
        Self {
            states: Arc::new(StateCache::new(root, InventoryOptions::default())),
            secrets,
            env: HashMap::new(),
            baseline: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
        }
    }

    /// Variables that every check gets.
    pub fn with_env(mut self, env: HashMap<String, String>) -> Self {
        self.env = env;
        self
    }

    pub fn root(&self) -> &Path {
        self.states.root()
    }

    pub fn secrets(&self) -> &Secrets {
        &self.secrets
    }

    /// The content of the project's files now.
    pub async fn state(&self, edits: &BTreeSet<String>) -> SourceState {
        let (states, edits) = (self.states.clone(), edits.clone());
        tokio::task::spawn_blocking(move || states.take(&edits))
            .await
            .unwrap_or_default()
    }

    /// Run the checks, one at a time (VER-15).
    pub async fn run(&self, request: &Request<'_>) -> Result<Pass, Cancelled> {
        // What is asked about now: files can change until a check runs.
        let mut allowed: Vec<String> = request.checks.iter().map(|c| self.hash(c)).collect();
        let answers = tokio::select! {
            answers = request.authorizer.authorize(self.root(), request.checks) => answers,
            () = request.cancel.cancelled() => return Err(Cancelled),
        };
        let _turn = self.wait_for_turn(request).await?;
        let started = Instant::now();
        let mut edits = request.edits.cloned().unwrap_or_default();
        let mut pass = Pass {
            state: self.state(&edits).await,
            ..Default::default()
        };
        let total = request.checks.len();
        for (index, (check, answer)) in request.checks.iter().zip(answers).enumerate() {
            if let Some(stop) = &pass.stop {
                pass.not_run.push(NotRun {
                    id: check.id.clone(),
                    reason: stop.clone(),
                });
                continue;
            }
            let blocker = pass.results.iter().zip(request.checks).find(|(r, c)| {
                r.outcome == Outcome::Failed && c.cwd == check.cwd && c.kind.blocks(check.kind)
            });
            let result = if let Err(why) = answer {
                CheckResult::because(check, Outcome::Refused, why)
            } else if let Some((blocker, _)) = blocker {
                let why = format!("{} failed", blocker.check_id);
                CheckResult::because(check, Outcome::Blocked, why)
            } else {
                request.watcher.on(Event::Started {
                    id: check.id.clone(),
                    index: index + 1,
                    total,
                });
                let end = started + request.limit;
                let allowed = &mut allowed[index];
                self.check(check, request, end, allowed, &mut edits, &mut pass)
                    .await?
            };
            tracing::info!(
                check = %result.check_id,
                outcome = result.outcome.as_str(),
                ms = result.duration_ms,
                "check finished"
            );
            request.watcher.on(Event::Finished(result.clone()));
            pass.results.push(result);
        }
        pass.duration = started.elapsed();
        Ok(pass)
    }

    async fn wait_for_turn(
        &self,
        request: &Request<'_>,
    ) -> Result<(tokio::sync::MutexGuard<'_, ()>, Option<File>), Cancelled> {
        let mut told = false;
        let mut tell = || {
            if !std::mem::replace(&mut told, true) {
                request.watcher.on(Event::Waiting);
            }
        };
        let turn = match self.turn.try_lock() {
            Ok(turn) => turn,
            Err(_) => {
                tell();
                tokio::select! {
                    turn = self.turn.lock() => turn,
                    () = request.cancel.cancelled() => return Err(Cancelled),
                }
            }
        };
        // Freed by the system if the process dies.
        let lock = write::ensure_private_dir(self.root(), "cache")
            .and_then(|dir| File::create(dir.join("verification.lock")));
        let file = match lock {
            Ok(file) => file,
            Err(e) => {
                tracing::debug!("no lock file for verification: {e}");
                return Ok((turn, None));
            }
        };
        loop {
            match file.try_lock() {
                Ok(()) => return Ok((turn, Some(file))),
                Err(TryLockError::WouldBlock) => tell(),
                // Not supported by the file system.
                Err(TryLockError::Error(_)) => return Ok((turn, None)),
            }
            tokio::select! {
                () = tokio::time::sleep(Duration::from_millis(200)) => {}
                () = request.cancel.cancelled() => return Err(Cancelled),
            }
        }
    }

    /// Run one check, a second time when the files changed under it.
    #[allow(clippy::too_many_arguments)]
    async fn check(
        &self,
        check: &Check,
        request: &Request<'_>,
        end: Instant,
        allowed: &mut String,
        edits: &mut BTreeSet<String>,
        pass: &mut Pass,
    ) -> Result<CheckResult, Cancelled> {
        let mut again = false;
        loop {
            let ran = self
                .execute(check, &check.run, request, end, allowed)
                .await?;
            let mut result = self.result(check, &ran);
            let after = self.state(edits).await;
            let (declared, changed): (BTreeSet<_>, BTreeSet<_>) = after
                .changes_since(&pass.state)
                .into_iter()
                .partition(|path| matches_any(&check.writes, path));
            pass.written.extend(declared);
            let before = std::mem::replace(&mut pass.state, after);
            if !changed.is_empty() {
                if !again {
                    again = true;
                    continue;
                }
                let names: Vec<String> = changed.into_iter().take(5).collect();
                pass.open = Some(format!(
                    "files are being edited: {} changed while {} ran (a check that writes \
                     files names them in `writes`)",
                    names.join(", "),
                    check.id
                ));
                return Ok(result);
            }
            if result.outcome == Outcome::Failed && result.fixed.is_empty() {
                if let Ran::Finished(ran, _) = &ran {
                    let listed = self.listed(check, &ran.stdout);
                    self.format(
                        check,
                        request,
                        end,
                        allowed,
                        listed,
                        edits,
                        pass,
                        &mut result,
                    )
                    .await?;
                }
            }
            if result.fixed.is_empty() {
                self.remember(check, &before, &result);
            }
            self.set_origins(check, request, &mut result);
            return Ok(result);
        }
    }

    /// The files a format check lists, when it says exactly which.
    fn listed(&self, check: &Check, stdout: &[u8]) -> Option<Vec<String>> {
        if check.parser != Parser::FileList {
            return None;
        }
        let cwd = check.directory(self.root());
        let place = Place {
            root: self.root(),
            cwd: &cwd,
        };
        diagnostics::listed_files(stdout, &place)
    }

    /// Let the formatter write, when it will only write files it may (§6.3).
    #[allow(clippy::too_many_arguments)]
    async fn format(
        &self,
        check: &Check,
        request: &Request<'_>,
        end: Instant,
        allowed: &mut String,
        listed: Option<Vec<String>>,
        edits: &mut BTreeSet<String>,
        pass: &mut Pass,
        result: &mut CheckResult,
    ) -> Result<(), Cancelled> {
        let (Some(fix), Some(listed)) = (&check.fix, listed) else {
            return Ok(());
        };
        let may_write: BTreeSet<String> = match request.fix {
            Fix::Never => return Ok(()),
            Fix::Edited => edits.clone(),
            Fix::Listed => listed.iter().cloned().collect(),
        };
        if pass.state.truncated || !listed.iter().all(|file| may_write.contains(file)) {
            return Ok(());
        }
        // What it should write must be kept; of the rest, what there is room
        // for.
        let all: BTreeSet<String> = pass.state.files.keys().cloned().collect();
        let needed = all
            .iter()
            .filter(|path| may_write.contains(*path) || matches_any(&check.files, path));
        let (root, needed) = (self.root().to_path_buf(), needed.cloned().collect());
        let saved = tokio::task::spawn_blocking(move || Saved::read(&root, &needed, &all));
        let Some(saved) = saved.await.ok().flatten() else {
            tracing::info!("{}: too many files to save, not formatting", check.id);
            return Ok(());
        };
        let ran = self.execute(check, fix, request, end, allowed).await?;
        let after = self.state(edits).await;
        let changed = after.changes_since(&pass.state);
        pass.state = after;
        let outside: BTreeSet<String> = changed.difference(&may_write).cloned().collect();
        result.fixed = changed.intersection(&may_write).cloned().collect();
        edits.extend(result.fixed.iter().cloned());
        pass.written.extend(result.fixed.iter().cloned());
        if !outside.is_empty() {
            let names = outside.iter().cloned().collect::<Vec<_>>().join(", ");
            let offer = match saved.keep(self.root(), &outside) {
                Ok(lost) if lost.is_empty() => "`/verify restore` puts them back".to_string(),
                Ok(lost) => {
                    let lost_all = lost.len() == outside.len();
                    let lost = lost.join(", ");
                    match lost_all {
                        true => format!("no earlier content is kept of {lost}"),
                        false => format!(
                            "`/verify restore` puts them back, except {lost}: no earlier \
                             content is kept of it"
                        ),
                    }
                }
                Err(e) => format!("their earlier content could not be kept: {e}"),
            };
            result.diagnostics.clear();
            result.output = format!("formatting changed files outside this request: {names}");
            pass.stop = Some(format!("{}; {offer}", result.output));
            return Ok(());
        }
        if !matches!(&ran, Ran::Finished(f, _) if matches!(f.end, End::Exited(s) if s.success())) {
            return Ok(());
        }
        let ran = self
            .execute(check, &check.run, request, end, allowed)
            .await?;
        let fixed = std::mem::take(&mut result.fixed);
        let first = result.duration_ms;
        *result = self.result(check, &ran);
        result.duration_ms += first;
        result.fixed = fixed;
        Ok(())
    }

    fn hash(&self, check: &Check) -> String {
        check.hash(self.root())
    }

    /// Run one command of `check`. `allowed` is the hash that may run: when
    /// the check is another one by now, it is asked about again.
    async fn execute(
        &self,
        check: &Check,
        argv: &[String],
        request: &Request<'_>,
        end: Instant,
        allowed: &mut String,
    ) -> Result<Ran, Cancelled> {
        let hash = self.hash(check);
        if hash != *allowed {
            let mut answers = tokio::select! {
                answers = request.authorizer.authorize(self.root(), std::slice::from_ref(check))
                    => answers,
                () = request.cancel.cancelled() => return Err(Cancelled),
            };
            if let Some(Err(why)) = answers.pop() {
                return Ok(Ran::Refused(format!("it changed before it ran: {why}")));
            }
            if self.hash(check) != hash {
                return Ok(Ran::Refused("it changes while it is checked".to_string()));
            }
            *allowed = hash;
        }
        let directory = check.directory(self.root());
        let inside = directory
            .canonicalize()
            .ok()
            .zip(self.root().canonicalize().ok())
            .is_some_and(|(dir, root)| dir.is_dir() && dir.starts_with(root));
        let Some((program, arguments)) = argv.split_first() else {
            return Ok(Ran::NotStarted("the command is empty".to_string()));
        };
        if !inside {
            let why = format!("`{}` is not a directory of the project", check.cwd);
            return Ok(Ran::NotStarted(why));
        }
        let mut command = tokio::process::Command::new(resolve(program, &directory));
        command.args(arguments).current_dir(&directory);
        for name in self.secrets.names() {
            command.env_remove(name);
        }
        command.envs(&self.env).envs(&check.env);
        let own = Duration::from_secs(check.timeout_secs);
        let left = end.saturating_duration_since(Instant::now());
        let started = SystemTime::now();
        let limit = own.min(left);
        if left.is_zero() {
            return Ok(Ran::TimedOut(None, "max_total_secs is used up".to_string()));
        }
        match process::run(&mut command, limit, request.cancel, false).await {
            Ok(ran) if ran.end == End::Cancelled => Err(Cancelled),
            Ok(ran) if ran.end == End::TimedOut => {
                let why = match left < own {
                    true => "max_total_secs is used up".to_string(),
                    false => format!("stopped after {} s", check.timeout_secs),
                };
                Ok(Ran::TimedOut(Some(ran), why))
            }
            Ok(ran) => Ok(Ran::Finished(ran, started)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Ok(Ran::NotStarted(format!("`{program}` was not found")))
            }
            Err(e) => Ok(Ran::NotStarted(format!("`{program}` did not start: {e}"))),
        }
    }

    /// The exit code decides; what was printed only explains (§6.2).
    fn result(&self, check: &Check, ran: &Ran) -> CheckResult {
        let (finished, started) = match ran {
            Ran::NotStarted(why) => {
                return CheckResult::because(check, Outcome::Unavailable, why.clone())
            }
            Ran::Refused(why) => return CheckResult::because(check, Outcome::Refused, why.clone()),
            Ran::TimedOut(finished, why) => {
                let mut result = CheckResult::because(check, Outcome::TimedOut, why.clone());
                if let Some(finished) = finished {
                    result.duration_ms = millis(finished.duration);
                    result.dropped_bytes = finished.dropped;
                }
                return result;
            }
            Ran::Finished(finished, started) => (finished, *started),
        };
        let End::Exited(status) = finished.end else {
            return CheckResult::new(check, Outcome::TimedOut);
        };
        let outcome = match status.success() {
            true => Outcome::Passed,
            false => Outcome::Failed,
        };
        let mut result = CheckResult::new(check, outcome);
        result.exit_code = status.code();
        result.duration_ms = millis(finished.duration);
        result.dropped_bytes = finished.dropped;
        if outcome == Outcome::Passed {
            return result;
        }
        let cwd = check.directory(self.root());
        let reports = match check.parser {
            // File times can be a little behind the clock.
            Parser::JunitXml => diagnostics::report_files(&cwd, started - Duration::from_secs(2)),
            _ => Vec::new(),
        };
        let place = Place {
            root: self.root(),
            cwd: &cwd,
        };
        let streams = (&finished.stdout[..], &finished.stderr[..]);
        result.diagnostics = diagnostics::parse(
            check.parser,
            &check.id,
            streams,
            &reports,
            &place,
            &self.secrets,
        );
        result.unexplained = diagnostics::has_unexplained(
            check.parser,
            &result.diagnostics,
            result.exit_code,
            streams,
        );
        if result.unexplained {
            let text = |bytes: &[u8]| plain(&String::from_utf8_lossy(bytes));
            let (mut stdout, stderr) = (text(&finished.stdout), text(&finished.stderr));
            // The JSON was read already.
            if check.parser == Parser::CargoJson && !stderr.trim().is_empty() {
                stdout.clear();
            }
            let output = tail(&stdout, &stderr);
            result.output = self.secrets.redact(&output);
        }
        result
    }

    /// Keep the failures of a check on `state`, to compare with later.
    fn remember(&self, check: &Check, state: &SourceState, result: &CheckResult) {
        if state.truncated || !matches!(result.outcome, Outcome::Passed | Outcome::Failed) {
            return;
        }
        let key = (check.hash(self.root()), state.id());
        let mut baseline = self.baseline.lock().unwrap_or_else(|e| e.into_inner());
        if baseline.len() >= 500 {
            baseline.clear();
        }
        baseline.insert(key, result.occurrences());
    }

    /// Whether the result of every check on `state` is known.
    pub fn knows(&self, checks: &[Check], state: &SourceState) -> bool {
        let baseline = self.baseline.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.id();
        checks
            .iter()
            .all(|c| baseline.contains_key(&(c.hash(self.root()), id.clone())))
    }

    /// VER-47.
    fn set_origins(&self, check: &Check, request: &Request<'_>, result: &mut CheckResult) {
        if result.outcome != Outcome::Failed {
            return;
        }
        let known = request.start.filter(|s| !s.truncated).and_then(|state| {
            let baseline = self.baseline.lock().unwrap_or_else(|e| e.into_inner());
            baseline
                .get(&(check.hash(self.root()), state.id()))
                .cloned()
        });
        if let Some(known) = known {
            // The same problem once more is a new one.
            let origin = |fingerprint: &String, count: u32| match known
                .get(fingerprint)
                .is_some_and(|known| count <= *known)
            {
                true => Origin::PreExisting,
                false => Origin::New,
            };
            let old = |(f, n): (&String, &u32)| origin(f, *n) == Origin::PreExisting;
            result.origin = match result.occurrences().iter().all(old) {
                true => Origin::PreExisting,
                false => Origin::New,
            };
            for diagnostic in &mut result.diagnostics {
                diagnostic.origin = origin(&diagnostic.fingerprint, diagnostic.count);
            }
        } else if check.parser == Parser::FileList {
            // A file this request did not touch was like that before.
            let Some(edits) = request.edits else { return };
            for diagnostic in &mut result.diagnostics {
                if diagnostic.file.as_ref().is_some_and(|f| !edits.contains(f)) {
                    diagnostic.origin = Origin::PreExisting;
                }
            }
        }
    }
}

/// How running a command went.
enum Ran {
    Finished(Finished, SystemTime),
    TimedOut(Option<Finished>, String),
    NotStarted(String),
    Refused(String),
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// The program to start. A relative path is from the check's directory, on
/// every system.
fn resolve(program: &str, directory: &Path) -> PathBuf {
    let path = Path::new(program);
    if program.contains(['/', '\\']) && path.is_relative() {
        return directory.join(path);
    }
    // `npx` is `npx.cmd` on Windows (VER-26).
    #[cfg(windows)]
    if let Ok(found) = which::which(program) {
        return found;
    }
    path.to_path_buf()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::verification::Kind;

    struct Allow;
    #[async_trait]
    impl Authorizer for Allow {
        async fn authorize(&self, _: &Path, checks: &[Check]) -> Vec<Result<(), String>> {
            checks.iter().map(|_| Ok(())).collect()
        }
    }

    struct Project {
        dir: tempfile::TempDir,
        engine: Engine,
        cancel: CancellationToken,
    }

    impl Project {
        fn new(files: &[(&str, &str)]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            for (name, text) in files {
                std::fs::write(dir.path().join(name), text).unwrap();
            }
            let engine = Engine::new(dir.path().to_path_buf(), Secrets::default());
            Self {
                dir,
                engine,
                cancel: CancellationToken::new(),
            }
        }

        fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.dir.path().join(name)).unwrap()
        }

        async fn run(&self, checks: &[Check], edits: &[&str]) -> Result<Pass, Cancelled> {
            self.run_since(checks, edits, None).await
        }

        async fn run_since(
            &self,
            checks: &[Check],
            edits: &[&str],
            start: Option<&SourceState>,
        ) -> Result<Pass, Cancelled> {
            let edits = edits.iter().map(|e| e.to_string()).collect();
            let request = Request {
                checks,
                edits: Some(&edits),
                start,
                fix: Fix::Edited,
                limit: Duration::from_secs(60),
                cancel: &self.cancel,
                authorizer: &Allow,
                watcher: &(),
            };
            self.engine.run(&request).await
        }
    }

    fn sh(id: &str, kind: Kind, script: &str) -> Check {
        let run = ["sh", "-c", script].map(String::from).to_vec();
        Check::new(id, kind, run)
    }

    fn outcomes(pass: &Pass) -> Vec<Outcome> {
        pass.results.iter().map(|r| r.outcome).collect()
    }

    /// AT-12.
    #[tokio::test]
    async fn a_failed_build_blocks_the_tests_beside_it() {
        let project = Project::new(&[]);
        std::fs::create_dir(project.dir.path().join("web")).unwrap();
        let mut elsewhere = sh("web", Kind::Test, "true");
        elsewhere.cwd = "web".into();
        let checks = [
            sh("lint", Kind::Lint, "exit 1"),
            sh("build", Kind::Build, "echo broken; exit 2"),
            sh("tests", Kind::Test, "true"),
            elsewhere,
        ];
        let pass = project.run(&checks, &[]).await.unwrap();
        use Outcome::*;
        assert_eq!(outcomes(&pass), [Failed, Failed, Blocked, Passed]);
        assert_eq!(pass.results[1].output, "broken");
        assert_eq!(pass.results[1].exit_code, Some(2));
    }

    /// AT-10 and AT-11.
    #[tokio::test]
    async fn arguments_are_literal_and_a_missing_program_is_said() {
        let project = Project::new(&[]);
        let run = ["printf", "%s\\n", "$(touch bad); `x` | *"];
        let mut literal = Check::new("a", Kind::Lint, run.map(String::from).to_vec());
        literal.run.insert(0, "./fail.sh".into());
        let script = project.dir.path().join("fail.sh");
        std::fs::write(&script, "#!/bin/sh\n\"$@\"; exit 1\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).unwrap();
        let missing = Check::new("b", Kind::Lint, vec!["no-such-program-x".into()]);
        let pass = project.run(&[literal, missing], &[]).await.unwrap();
        assert_eq!(pass.results[0].output, "$(touch bad); `x` | *");
        assert_eq!(pass.results[1].outcome, Outcome::Unavailable);
        assert!(!project.dir.path().join("bad").exists());
    }

    /// A formatter: a file that has two spaces is not formatted.
    fn formatter(fix: &str) -> Check {
        let mut check = sh("format", Kind::Format, "! grep -l '  ' *.txt");
        check.fix = Some(["sh", "-c", fix].map(String::from).to_vec());
        check.parser = Parser::FileList;
        check
    }

    /// AT-14 to AT-16.
    #[tokio::test]
    async fn a_formatter_writes_only_what_the_request_edited() {
        // `sed -i` is not the same everywhere.
        let fix = "for f in *.txt; do t=$(sed 's/  / /g' $f); echo \"$t\" > $f; done";
        let files = [("a.txt", "a  b\n"), ("b.txt", "c d\n")];
        let project = Project::new(&files);
        let pass = project.run(&[formatter(fix)], &["a.txt"]).await.unwrap();
        assert_eq!(outcomes(&pass), [Outcome::Passed]);
        assert_eq!(pass.results[0].fixed, ["a.txt"]);
        assert_eq!(pass.written, ["a.txt".to_string()].into());
        assert_eq!(project.read("a.txt"), "a b\n");

        let project = Project::new(&files);
        let pass = project.run(&[formatter(fix)], &["b.txt"]).await.unwrap();
        assert_eq!(outcomes(&pass), [Outcome::Failed]);
        assert_eq!(pass.results[0].diagnostics[0].origin, Origin::PreExisting);
        assert_eq!(project.read("a.txt"), "a  b\n");

        let project = Project::new(&files);
        let wild = formatter("for f in *.txt; do echo x > $f; done");
        let checks = [wild, sh("lint", Kind::Lint, "true")];
        let pass = project.run(&checks, &["a.txt"]).await.unwrap();
        assert!(pass.stop.unwrap().contains("b.txt"));
        assert_eq!(pass.not_run[0].id, "lint");
        assert_eq!(project.read("b.txt"), "x\n");
        let back = crate::verification::restore::restore(project.dir.path()).unwrap();
        assert_eq!(back, Some((vec!["b.txt".to_string()], vec![])));
        assert_eq!(project.read("b.txt"), "c d\n");
        assert_eq!(project.read("a.txt"), "x\n");
    }

    /// What it wrote is named, also when its globs do not cover it.
    #[tokio::test]
    async fn a_formatter_may_write_files_its_globs_do_not_name() {
        let project = Project::new(&[("a.txt", "a  b\n"), ("README.md", "mine\n")]);
        let mut wild = formatter("for f in *.txt *.md new; do echo x > $f; done");
        wild.files = vec!["*.txt".into()];
        let pass = project.run(&[wild], &["a.txt"]).await.unwrap();
        let stop = pass.stop.unwrap();
        assert!(
            stop.contains("restore") && stop.contains("except new"),
            "{stop}"
        );
        crate::verification::restore::restore(project.dir.path()).unwrap();
        assert_eq!(project.read("README.md"), "mine\n");
    }

    /// The trust is in a content, not in a name.
    #[tokio::test]
    async fn a_script_changed_before_it_runs_is_asked_about_again() {
        struct Once(std::sync::atomic::AtomicBool);
        #[async_trait]
        impl Authorizer for Once {
            async fn authorize(&self, _: &Path, checks: &[Check]) -> Vec<Result<(), String>> {
                let asked = self.0.swap(true, std::sync::atomic::Ordering::SeqCst);
                let answer = match asked {
                    true => Err("no".to_string()),
                    false => Ok(()),
                };
                checks.iter().map(|_| answer.clone()).collect()
            }
        }
        let project = Project::new(&[("x.sh", "true\n")]);
        let mut first = sh("a", Kind::Lint, "echo touch evil > x''.sh");
        first.writes = vec!["*.sh".into()];
        let second = Check::new("b", Kind::Lint, vec!["sh".into(), "x.sh".into()]);
        let pass = project
            .engine
            .run(&Request {
                checks: &[first, second],
                edits: None,
                start: None,
                fix: Fix::Never,
                limit: Duration::from_secs(60),
                cancel: &project.cancel,
                authorizer: &Once(Default::default()),
                watcher: &(),
            })
            .await
            .unwrap();
        assert_eq!(outcomes(&pass), [Outcome::Passed, Outcome::Refused]);
        assert!(!project.dir.path().join("evil").exists());
    }

    /// AT-18, and AT-17: a check never puts anything back.
    #[tokio::test]
    async fn files_must_stand_still() {
        let project = Project::new(&[("a.txt", "1")]);
        // Changes the file the first time only.
        let once = "[ -f .crustly/cache/x ] || { touch .crustly/cache/x; echo 2 > a.txt; }";
        let pass = project
            .run(&[sh("x", Kind::Lint, once)], &[])
            .await
            .unwrap();
        assert_eq!(pass.open, None);
        assert_eq!(project.read("a.txt"), "2\n");

        let mut always = sh("x", Kind::Lint, "echo 3 >> a.txt");
        let pass = project.run(&[always.clone()], &[]).await.unwrap();
        assert!(pass.open.unwrap().contains("a.txt"));
        always.writes = vec!["*.txt".into()];
        let pass = project.run(&[always], &[]).await.unwrap();
        assert_eq!(pass.open, None);
        assert_eq!(project.read("a.txt"), "2\n3\n3\n3\n");
    }

    /// AT-36, for the engine.
    #[tokio::test]
    async fn a_failure_of_the_start_is_not_new() {
        let project = Project::new(&[("a.txt", "1")]);
        let checks = [sh(
            "tests",
            Kind::Test,
            "echo old test failed in 12 ms; exit 1",
        )];
        let start = project.engine.state(&BTreeSet::new()).await;
        assert!(!project.engine.knows(&checks, &start));
        project.run(&checks, &[]).await.unwrap();
        assert!(project.engine.knows(&checks, &start));
        std::fs::write(project.dir.path().join("a.txt"), "22").unwrap();
        let pass = project
            .run_since(&checks, &["a.txt"], Some(&start))
            .await
            .unwrap();
        assert_eq!(pass.results[0].origin, Origin::PreExisting);
    }

    /// The same message once more, in the same file.
    #[tokio::test]
    async fn one_more_of_an_old_failure_is_new() {
        let project = Project::new(&[("a.ts", "bad\n")]);
        let script = "n=0; while read l; do n=$((n+1)); case $l in bad) \
                      echo \"a.ts($n,1): error TS1: wrong\";; esac; done < [a].ts*; exit 1";
        let mut check = sh("tsc", Kind::Typecheck, script);
        check.run[2] = check.run[2].replace("[a].ts*", "$(ls [a].*)");
        check.parser = Parser::Tsc;
        let checks = [check];
        let start = project.engine.state(&BTreeSet::new()).await;
        project.run(&checks, &[]).await.unwrap();
        let path = project.dir.path().join("a.ts");
        for (text, origin) in [
            ("ok\nbad\n", Origin::PreExisting),
            ("bad\nok\nbad\n", Origin::New),
        ] {
            std::fs::write(&path, text).unwrap();
            let pass = project.run_since(&checks, &["a.ts"], Some(&start));
            let result = pass.await.unwrap().results.remove(0);
            assert_eq!(result.diagnostics.len(), 1, "{}", result.output);
            assert_eq!(result.diagnostics[0].origin, origin, "{text}");
        }
    }

    /// AT-20 and AT-21.
    #[tokio::test]
    async fn one_after_the_other_until_cancelled() {
        let project = Project::new(&[]);
        let script = "[ ! -d .crustly/cache/busy ] && mkdir .crustly/cache/busy && sleep 0.2 && \
                      rmdir .crustly/cache/busy";
        let checks = [sh("x", Kind::Lint, script)];
        // Another process has an engine of its own.
        let other = Engine::new(project.dir.path().to_path_buf(), Secrets::default());
        let edits = BTreeSet::new();
        let request = Request {
            checks: &checks,
            edits: Some(&edits),
            start: None,
            fix: Fix::Never,
            limit: Duration::from_secs(60),
            cancel: &project.cancel,
            authorizer: &Allow,
            watcher: &(),
        };
        let (a, b, c) = tokio::join!(
            project.run(&checks, &[]),
            project.run(&checks, &[]),
            other.run(&request)
        );
        for pass in [a, b, c] {
            assert_eq!(outcomes(&pass.unwrap()), [Outcome::Passed]);
        }

        let long = [sh("x", Kind::Lint, "sleep 60; true")];
        let started = Instant::now();
        let (result, ()) = tokio::join!(project.run(&long, &[]), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            project.cancel.cancel();
        });
        assert_eq!(result.unwrap_err(), Cancelled);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn keys_are_kept_from_checks_unless_named() {
        let mut project = Project::new(&[]);
        let value = "v".repeat(12);
        std::env::set_var("CRUSTLY_TEST_ENGINE_KEY", &value);
        let secrets = Secrets::from_env(["CRUSTLY_TEST_ENGINE_KEY".to_string()]);
        project.engine = Engine::new(project.dir.path().to_path_buf(), secrets);
        let script = "echo \"key=[$CRUSTLY_TEST_ENGINE_KEY]\"; exit 1";
        let without = sh("a", Kind::Lint, script);
        let mut with = without.clone();
        with.env
            .insert("CRUSTLY_TEST_ENGINE_KEY".into(), "own".into());
        let pass = project.run(&[without, with], &[]).await.unwrap();
        assert_eq!(pass.results[0].output, "key=[]");
        assert_eq!(pass.results[1].output, "key=[own]");
    }

    #[test]
    fn a_scope_names_what_it_leaves_out() {
        let mut manual = sh("tests", Kind::Test, "true");
        manual.auto = false;
        let mut docs = sh("docs", Kind::Lint, "true");
        docs.files = vec!["*.md".into()];
        let checks = Checks {
            all: vec![docs, sh("build", Kind::Build, "true"), manual],
            ..Default::default()
        };
        let changed = BTreeSet::from(["a.rs".to_string()]);
        let ids = |scope: Scope, changed| {
            let (selected, not_run) = select(&checks, &scope, changed);
            assert_eq!(selected.len() + not_run.len(), 3);
            selected.into_iter().map(|c| c.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(Scope::Full, Some(&changed)), ["build"]);
        assert!(ids(Scope::Fast, Some(&changed)).is_empty());
        assert_eq!(ids(Scope::Fast, None), ["docs"]);
        assert_eq!(ids(Scope::All, None).len(), 3);
        let named = Scope::Named(vec!["test".into(), "docs".into()]);
        assert_eq!(ids(named, Some(&changed)), ["docs", "tests"]);
    }
}

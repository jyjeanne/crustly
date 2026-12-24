//! Running commands so that nothing of them is left behind: the tools, the
//! project's checks (`verification`) and `/init --verify-commands` use it.
//!
//! - [`output`] for a tool's command. It keeps the terminal's process group,
//!   so that Ctrl+C still reaches it in one-shot runs.
//! - [`run`] for a command Crustly runs by itself: in its own process group,
//!   killed as a whole however the command ended.
//!
//! Both read the two streams at the same time and keep a bounded part of
//! each: the start and the end.

use std::collections::BTreeMap;
use std::future::Future;
use std::process::{ExitStatus, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

/// Kept of each stream: this much of its start...
const HEAD_BYTES: usize = 256 * 1024;
/// ...and of its end.
const TAIL_BYTES: usize = 768 * 1024;

/// How long to wait for the end of a stream once its command has ended: a
/// process that left the group can hold it open.
const DRAIN: Duration = Duration::from_secs(2);

/// What is kept of one stream.
#[derive(Debug, Default)]
struct Kept {
    head: Vec<u8>,
    tail: Vec<u8>,
    dropped: u64,
}

impl Kept {
    fn push(&mut self, mut bytes: &[u8]) {
        let room = HEAD_BYTES.saturating_sub(self.head.len());
        if room > 0 {
            let (head, rest) = bytes.split_at(room.min(bytes.len()));
            self.head.extend_from_slice(head);
            bytes = rest;
        }
        self.tail.extend_from_slice(bytes);
        // Cut now and then only: each cut moves the whole tail.
        if self.tail.len() > 2 * TAIL_BYTES {
            self.cut();
        }
    }

    fn cut(&mut self) {
        let extra = self.tail.len().saturating_sub(TAIL_BYTES);
        self.tail.drain(..extra);
        self.dropped += extra as u64;
    }

    /// The bytes, with a line that says where some are missing, and how many
    /// are.
    fn finish(&mut self) -> (Vec<u8>, u64) {
        self.cut();
        let mut all = std::mem::take(&mut self.head);
        if self.dropped > 0 {
            all.extend_from_slice(
                format!("\n[... {} bytes left out ...]\n", self.dropped).as_bytes(),
            );
        }
        all.append(&mut self.tail);
        (all, self.dropped)
    }
}

type Shared = Arc<Mutex<Kept>>;

async fn read_into(stream: Option<impl AsyncRead + Unpin>, kept: Shared) {
    let Some(mut stream) = stream else { return };
    let mut buffer = vec![0u8; 64 * 1024];
    while let Ok(n @ 1..) = stream.read(&mut buffer).await {
        kept.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(&buffer[..n]);
    }
}

/// Read both streams of `child` until they end.
fn read_streams(child: &mut Child) -> (impl std::future::Future<Output = ()>, Shared, Shared) {
    let (out, err) = (Shared::default(), Shared::default());
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (to_out, to_err) = (out.clone(), err.clone());
    let reading = async move {
        tokio::join!(read_into(stdout, to_out), read_into(stderr, to_err));
    };
    (reading, out, err)
}

fn finish(kept: &Shared) -> (Vec<u8>, u64) {
    kept.lock().unwrap_or_else(|e| e.into_inner()).finish()
}

fn piped(command: &mut Command) -> &mut Command {
    command
        // Inherited, stdin is the terminal: a command that reads it would
        // take the keys typed in the TUI and wait until the timeout.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
}

/// Run `command` and collect its output. When the future is dropped - at a
/// timeout or a cancellation - the command is killed with everything it
/// started: killing the shell alone leaves its `cargo test` running.
pub(crate) async fn output(command: &mut Command) -> std::io::Result<Output> {
    let mut child = piped(command).spawn()?;
    let mut tree = KillTree::new(child.id(), false);
    let (reading, out, err) = read_streams(&mut child);
    let (status, ()) = tokio::join!(child.wait(), reading);
    tree.disarm();
    Ok(Output {
        status: status?,
        stdout: finish(&out).0,
        stderr: finish(&err).0,
    })
}

/// What a tool says of a command the user stopped.
pub(crate) const STOPPED: &str = "Stopped: the user cancelled the request";

/// How long a program that was told to end has for it.
#[cfg(not(windows))]
const GRACE: Duration = Duration::from_secs(5);

/// [`output`] with a time limit; `None` when it was reached. The command and
/// what it started are then asked to end before they are killed: git removes
/// its lock files on the way out, and nobody else can tell whose they are.
/// Windows has no such request.
pub(crate) async fn output_within(
    command: &mut Command,
    limit: Duration,
) -> std::io::Result<Option<Output>> {
    let child = piped(command).spawn()?;
    let id = child.id();
    let output = child.wait_with_output();
    tokio::pin!(output);
    let mut tree = KillTree::new(id, false);
    if let Ok(result) = tokio::time::timeout(limit, &mut output).await {
        tree.disarm();
        return result.map(Some);
    }
    #[cfg(not(windows))]
    if let Some(root) = id {
        let ids: Vec<String> = family(root).iter().map(u32::to_string).collect();
        signal("-TERM", &ids);
        if tokio::time::timeout(GRACE, &mut output).await.is_err() {
            signal("-KILL", &ids);
        }
    }
    Ok(None)
}

/// Programs left running on purpose, by process id.
static BACKGROUND: Mutex<BTreeMap<u32, oneshot::Receiver<()>>> = Mutex::new(BTreeMap::new());

/// Let `child` run on its own. [`ended`] tells when it is over.
pub(crate) fn leave_running(mut child: std::process::Child) -> u32 {
    let (over, ended) = oneshot::channel();
    let id = child.id();
    BACKGROUND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, ended);
    std::thread::spawn(move || {
        let _ = child.wait();
        let _ = over.send(());
    });
    id
}

/// Resolves when the program that [`leave_running`] gave this id for ends.
/// Can be asked for once.
pub(crate) fn ended(id: u32) -> Option<impl Future<Output = ()> + Send + 'static> {
    let mut running = BACKGROUND.lock().unwrap_or_else(|e| e.into_inner());
    let ended = running.remove(&id)?;
    Some(async move {
        let _ = ended.await;
    })
}

/// Why a command run by [`run`] is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Exited(ExitStatus),
    TimedOut,
    Cancelled,
}

/// A finished command. Each stream is cut to its start and its end.
#[derive(Debug)]
pub struct Finished {
    pub end: End,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Bytes of both streams that were not kept.
    pub dropped: u64,
    pub duration: Duration,
}

/// Run `command` in its own process group, for at most `limit`. The whole
/// group is killed at the end, also after a success. An error means that it
/// did not start.
///
/// With `show`, the output goes to standard error instead of being kept.
pub async fn run(
    command: &mut Command,
    limit: Duration,
    cancel: &CancellationToken,
    show: bool,
) -> std::io::Result<Finished> {
    let started = Instant::now();
    piped(command);
    if show {
        command.stdout(std::io::stderr()).stderr(Stdio::inherit());
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let group = KillTree::new(child.id(), true);
    let (reading, out, err) = read_streams(&mut child);
    let reading = tokio::spawn(reading);
    let end = tokio::select! {
        status = child.wait() => End::Exited(status?),
        () = tokio::time::sleep(limit) => End::TimedOut,
        () = cancel.cancelled() => End::Cancelled,
    };
    // Off the async threads: it runs a program and waits for it.
    let _ = tokio::task::spawn_blocking(move || drop(group)).await;
    let mut reading = reading;
    if tokio::time::timeout(DRAIN, &mut reading).await.is_err() {
        reading.abort();
    }
    let ((stdout, a), (stderr, b)) = (finish(&out), finish(&err));
    Ok(Finished {
        end,
        stdout,
        stderr,
        dropped: a + b,
        duration: started.elapsed(),
    })
}

/// Kills a process and its descendants when dropped.
struct KillTree {
    root: Option<u32>,
    /// Whether the process leads a group of its own.
    group: bool,
}

impl KillTree {
    fn new(root: Option<u32>, group: bool) -> Self {
        Self { root, group }
    }

    fn disarm(&mut self) {
        self.root = None;
    }
}

impl Drop for KillTree {
    fn drop(&mut self) {
        if let Some(root) = self.root {
            kill_tree(root, self.group);
        }
    }
}

#[cfg(windows)]
fn kill_tree(root: u32, _group: bool) {
    let _ = std::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &root.to_string()])
        .output();
}

#[cfg(not(windows))]
fn kill_tree(root: u32, group: bool) {
    let mut ids: Vec<String> = family(root).iter().map(u32::to_string).collect();
    if group {
        // The group outlives its leader while a member is left.
        ids.push(format!("-{root}"));
    }
    signal("-KILL", &ids);
}

/// Our child `root` and its descendants.
#[cfg(not(windows))]
fn family(root: u32) -> Vec<u32> {
    tree(root, std::process::id(), &processes())
}

#[cfg(not(windows))]
fn signal(signal: &str, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    // Some may have ended meanwhile.
    let _ = std::process::Command::new("kill")
        .args([signal, "--"])
        .args(ids)
        .output();
}

/// `root` and its descendants among `processes` (id, parent). Empty when
/// `root` is not a child of `parent`: it ended, and its id may be another's.
#[cfg(not(windows))]
fn tree(root: u32, parent: u32, processes: &[(u32, u32)]) -> Vec<u32> {
    if !processes.contains(&(root, parent)) {
        return Vec::new();
    }
    let mut ids = vec![root];
    let mut next = 0;
    while let Some(&id) = ids.get(next) {
        next += 1;
        for (child, _) in processes.iter().filter(|(_, parent)| *parent == id) {
            if !ids.contains(child) {
                ids.push(*child);
            }
        }
    }
    ids
}

/// Every process as (id, parent).
#[cfg(not(windows))]
fn processes() -> Vec<(u32, u32)> {
    // Small Linux images have no `ps`.
    let listed: Vec<_> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            // `id (name) state parent ...`, where the name can hold anything.
            let parent = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?;
            Some((id, parent.parse().ok()?))
        })
        .collect();
    if !listed.is_empty() {
        return listed;
    }
    let Ok(output) = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid="])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut ids = line.split_whitespace().map(str::parse);
            Some((ids.next()?.ok()?, ids.next()?.ok()?))
        })
        .collect()
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_tree_holds_descendants_only() {
        let all = [(10, 1), (11, 10), (12, 11), (20, 1), (21, 20)];
        assert_eq!(tree(10, 1, &all), [10, 11, 12]);
        assert!(tree(11, 1, &all).is_empty(), "not our child");
        assert!(tree(99, 1, &all).is_empty());
    }

    #[tokio::test]
    async fn output_is_collected() {
        let result = output(Command::new("sh").args(["-c", "echo out; echo err >&2; exit 3"]))
            .await
            .unwrap();
        assert_eq!(result.stdout, b"out\n");
        assert_eq!(result.stderr, b"err\n");
        assert_eq!(result.status.code(), Some(3));
    }

    /// The command of a compound line is not the shell itself.
    #[tokio::test]
    async fn what_the_shell_started_ends_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut command = Command::new("sh");
        command
            .args(["-c", "sh -c 'echo $$ > inner; sleep 60; true'; true"])
            .current_dir(dir.path());
        let inner = dir.path().join("inner");
        let written = || std::fs::read_to_string(&inner).is_ok_and(|text| text.ends_with('\n'));
        tokio::select! {
            result = output(&mut command) => panic!("ended early: {result:?}"),
            () = async {
                while !written() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            } => {}
        }
        let id: u32 = std::fs::read_to_string(&inner)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        for _ in 0..200 {
            let alive = std::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &id.to_string()])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default();
            // A zombie waits for its new parent only.
            if alive.is_empty() || alive.starts_with('Z') {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("process {id} is still running");
    }

    fn sh(script: &str, dir: &std::path::Path) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]).current_dir(dir);
        command
    }

    /// AT-2: nothing is left after a timeout or a cancellation, and nothing
    /// in the background after a success.
    #[tokio::test]
    async fn a_finished_run_leaves_no_process() {
        let dir = tempfile::tempdir().unwrap();
        let late = dir.path().join("late");
        let never = CancellationToken::new();
        let long = Duration::from_secs(30);

        let script = "(sleep 1; touch late) & sleep 60; true";
        let limit = Duration::from_millis(200);
        let result = run(&mut sh(script, dir.path()), limit, &never, false).await;
        assert_eq!(result.unwrap().end, End::TimedOut);

        let cancel = CancellationToken::new();
        cancel.cancel();
        let result = run(&mut sh(script, dir.path()), long, &cancel, false).await;
        assert_eq!(result.unwrap().end, End::Cancelled);

        let started = Instant::now();
        let script = "(sleep 1; touch late) & echo ok";
        let result = run(&mut sh(script, dir.path()), long, &never, false)
            .await
            .unwrap();
        assert!(matches!(result.end, End::Exited(s) if s.success()));
        assert_eq!(result.stdout, b"ok\n");
        assert!(started.elapsed() < Duration::from_secs(1), "waited for it");

        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert!(!late.exists());
    }

    /// AT-13.
    #[tokio::test]
    async fn long_output_keeps_its_start_and_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let script = "echo first; head -c 50000000 /dev/zero | tr '\\0' x; echo; echo last";
        let never = CancellationToken::new();
        let limit = Duration::from_secs(60);
        let result = run(&mut sh(script, dir.path()), limit, &never, false)
            .await
            .unwrap();
        assert!(result.stdout.starts_with(b"first\n"));
        assert!(result.stdout.ends_with(b"last\n"));
        assert!(result.stdout.len() < HEAD_BYTES + TAIL_BYTES + 100);
        assert_eq!(
            result.dropped,
            50_000_012 - (HEAD_BYTES + TAIL_BYTES) as u64
        );
    }
}

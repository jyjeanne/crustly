//! Running a tool's command so that nothing of it is left behind.

use std::collections::BTreeMap;
use std::future::Future;
use std::process::{Output, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

/// How long a program that was told to end has for it.
#[cfg(not(windows))]
const GRACE: Duration = Duration::from_secs(5);

/// Run `command` and collect its output. When the future is dropped - at a
/// timeout or a cancellation - the command is killed with everything it
/// started: killing the shell alone leaves its `cargo test` running.
///
/// The command keeps the terminal's process group, so that Ctrl+C still
/// reaches it in one-shot runs.
pub(crate) async fn output(command: &mut Command) -> std::io::Result<Output> {
    let child = spawn(command)?;
    let id = child.id();
    let output = child.wait_with_output();
    tokio::pin!(output);
    // Declared last, so dropped first: once the shell is gone, its children
    // can no longer be told from others.
    let mut tree = KillTree(id);
    let result = (&mut output).await;
    tree.0 = None;
    result
}

/// [`output`] with a time limit; `None` when it was reached. The command and
/// what it started are then asked to end before they are killed: git removes
/// its lock files on the way out, and nobody else can tell whose they are.
/// Windows has no such request.
pub(crate) async fn output_within(
    command: &mut Command,
    limit: Duration,
) -> std::io::Result<Option<Output>> {
    let child = spawn(command)?;
    let id = child.id();
    let output = child.wait_with_output();
    tokio::pin!(output);
    let mut tree = KillTree(id);
    if let Ok(result) = tokio::time::timeout(limit, &mut output).await {
        tree.0 = None;
        return result.map(Some);
    }
    #[cfg(not(windows))]
    if let Some(root) = id {
        let ids = family(root);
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

fn spawn(command: &mut Command) -> std::io::Result<Child> {
    command
        // Inherited, stdin is the terminal: a command that reads it would
        // take the keys typed in the TUI and wait until the timeout.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
}

/// Kills a process and its descendants when dropped.
struct KillTree(Option<u32>);

impl Drop for KillTree {
    fn drop(&mut self) {
        if let Some(root) = self.0 {
            kill_tree(root);
        }
    }
}

#[cfg(windows)]
fn kill_tree(root: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &root.to_string()])
        .output();
}

#[cfg(not(windows))]
fn kill_tree(root: u32) {
    signal("-KILL", &family(root));
}

/// Our child `root` and its descendants.
#[cfg(not(windows))]
fn family(root: u32) -> Vec<u32> {
    tree(root, std::process::id(), &processes())
}

#[cfg(not(windows))]
fn signal(signal: &str, ids: &[u32]) {
    if ids.is_empty() {
        return;
    }
    // Some may have ended meanwhile.
    let _ = std::process::Command::new("kill")
        .arg(signal)
        .args(ids.iter().map(u32::to_string))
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
    use std::time::Duration;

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
}

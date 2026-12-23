//! Running a tool's command so that nothing of it is left behind.

use std::process::{Output, Stdio};
use tokio::process::Command;

/// Run `command` and collect its output. When the future is dropped - at a
/// timeout or a cancellation - the command is killed with everything it
/// started: killing the shell alone leaves its `cargo test` running.
///
/// The command keeps the terminal's process group, so that Ctrl+C still
/// reaches it in one-shot runs.
pub(crate) async fn output(command: &mut Command) -> std::io::Result<Output> {
    let child = command
        // Inherited, stdin is the terminal: a command that reads it would
        // take the keys typed in the TUI and wait until the timeout.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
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

/// What a tool says of a command the user stopped.
pub(crate) const STOPPED: &str = "Stopped: the user cancelled the request";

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
    let ids = tree(root, std::process::id(), &processes());
    if ids.is_empty() {
        return;
    }
    let ids = ids.iter().map(u32::to_string);
    // Some may have ended meanwhile.
    let _ = std::process::Command::new("kill")
        .arg("-KILL")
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

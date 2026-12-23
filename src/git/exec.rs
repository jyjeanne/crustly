//! The one place that starts `git`: the final commit, so that the user's
//! hooks and signing run as they configured them (docs/git-checkpoints.md
//! §7.5).

use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;

/// Another git may hold the index for a moment (GIT-26).
pub(super) const LOCK_RETRIES: usize = 3;
pub(super) const LOCK_PAUSE: Duration = Duration::from_millis(650);
/// Kept of what the hooks print.
const MAX_OUTPUT: usize = 8_000;

pub struct Outcome {
    pub success: bool,
    /// What git and the hooks said, secrets removed.
    pub output: String,
}

/// The commit of exactly `paths`, relative to `top`. `new` are those git
/// does not know yet. What the user staged besides stays staged.
pub async fn commit(
    top: &Path,
    paths: &[String],
    new: &[String],
    message: &str,
    timeout: Duration,
) -> Result<Outcome> {
    let git = program().await?;
    if !new.is_empty() {
        let list = list_file(new)?;
        let from = format!("--pathspec-from-file={}", list.path().display());
        let args = ["add", "--intent-to-add", &from, "--pathspec-file-nul"];
        let added = run(&git, top, &args, timeout).await?;
        if !added.success {
            return Ok(added);
        }
    }
    let list = list_file(paths)?;
    let mut text = tempfile::NamedTempFile::new()?;
    text.write_all(message.as_bytes())?;
    text.flush()?;
    let file = format!("--file={}", text.path().display());
    let from = format!("--pathspec-from-file={}", list.path().display());
    let args = [
        // Without an identity git may make one up (GIT-54).
        "-c",
        "user.useConfigOnly=true",
        "commit",
        "--only",
        "--cleanup=whitespace",
        &file,
        &from,
        "--pathspec-file-nul",
    ];
    run(&git, top, &args, timeout).await
}

fn list_file(paths: &[String]) -> Result<tempfile::NamedTempFile> {
    let mut file = tempfile::NamedTempFile::new()?;
    for path in paths {
        file.write_all(path.as_bytes())?;
        file.write_all(b"\0")?;
    }
    file.flush()?;
    Ok(file)
}

/// `git`, new enough to take a list of files (GIT-53).
async fn program() -> Result<PathBuf> {
    let git = which::which("git").context("the `git` program is needed to commit")?;
    let output = Command::new(&git).arg("version").output().await?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if parse_version(&text).is_some_and(|version| version < (2, 26)) {
        bail!(
            "git 2.26 or newer is needed to commit; this is {}",
            text.trim()
        );
    }
    Ok(git)
}

fn parse_version(text: &str) -> Option<(u32, u32)> {
    let version = text.split_whitespace().nth(2)?;
    let mut parts = version.split('.').map(str::parse);
    Some((parts.next()?.ok()?, parts.next()?.ok()?))
}

async fn run(git: &Path, top: &Path, args: &[&str], timeout: Duration) -> Result<Outcome> {
    let mut tries = 0;
    loop {
        let mut command = Command::new(git);
        command
            .args(args)
            .current_dir(top)
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true");
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
            command.env_remove(name);
        }
        // Dropped at the timeout, it ends with everything it started.
        let output = crate::llm::tools::process::output(&mut command);
        let output = match tokio::time::timeout(timeout, output).await {
            Ok(output) => output?,
            Err(_) => {
                return Ok(Outcome {
                    success: false,
                    output: format!(
                        "stopped after {} s: a hook, or signing, did not end",
                        timeout.as_secs()
                    ),
                })
            }
        };
        let text = [output.stdout, output.stderr].concat();
        let text = String::from_utf8_lossy(&text).into_owned();
        let locked = !output.status.success() && text.contains("index.lock");
        if locked && tries < LOCK_RETRIES {
            tries += 1;
            tokio::time::sleep(LOCK_PAUSE).await;
            continue;
        }
        return Ok(Outcome {
            success: output.status.success(),
            output: redacted(&text),
        });
    }
}

/// `text` without what looks like a secret or drives a terminal.
fn redacted(text: &str) -> String {
    let findings = crate::memory::secret_scan::scan_lines(text);
    let lines: Vec<String> = text
        .lines()
        .enumerate()
        .map(
            |(i, line)| match findings.iter().find(|f| f.line == i + 1) {
                Some(finding) => format!("[line withheld: {}]", finding.rule),
                None => line.chars().filter(|c| !c.is_control()).collect(),
            },
        )
        .collect();
    let text = lines.join("\n");
    let text = text.trim();
    // The end says what failed.
    let skip = text.chars().count().saturating_sub(MAX_OUTPUT);
    text.chars().skip(skip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("git version 2.43.0"), Some((2, 43)));
        let windows = "git version 2.9.0.windows.1";
        assert_eq!(parse_version(windows), Some((2, 9)));
        assert_eq!(parse_version("nonsense"), None);
    }
}

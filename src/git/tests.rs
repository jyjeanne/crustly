//! Checkpoints and recorded changes (docs/git-checkpoints.md §13), with the
//! real git next to them.

use super::test_support::Repo as Project;
use super::*;
use crate::llm::agent::edit_set::recorder::Writes;
use crate::llm::agent::edit_set::Content;
#[cfg(unix)]
use crate::llm::agent::edit_set::Source;
use crate::llm::agent::test_support::{context, session};
use crate::services::ServiceContext;
use std::collections::BTreeSet;

/// A project, its service and a session.
pub(super) struct Bench {
    pub project: Project,
    pub context: ServiceContext,
    pub git: Arc<GitService>,
    pub session: Uuid,
}

impl Bench {
    pub async fn new(project: Project) -> Self {
        Self::with_config(project, GitConfig::default()).await
    }

    pub async fn with_config(project: Project, config: GitConfig) -> Self {
        let context = context().await;
        let session = session(&context).await;
        let root = project.path().to_path_buf();
        let git = Arc::new(GitService::new(context.pool(), config, root));
        Self {
            project,
            context,
            git,
            session,
        }
    }

    pub fn task(&self, label: &str) -> Arc<TaskRecorder> {
        self.git.recorder(self.session, PlanStep::default(), label)
    }

    pub fn abs(&self, path: &str) -> PathBuf {
        crate::llm::tools::sandbox::resolve_in(path, self.project.path())
    }

    /// Write files as an edit tool does; `None` deletes.
    pub async fn edit(&self, task: &Arc<TaskRecorder>, files: &[(&str, Option<&str>)]) {
        let paths = files.iter().map(|(p, _)| self.abs(p)).collect();
        let recording = task.begin(Writes::Files(paths), None).await.unwrap();
        for (path, text) in files {
            match text {
                Some(text) => self.project.write(path, text),
                None => std::fs::remove_file(self.abs(path)).unwrap(),
            }
        }
        if let Some(recording) = recording {
            assert_eq!(recording.finish().await, Vec::<String>::new());
        }
    }

    /// Run a shell command; returns the notes.
    #[cfg(unix)]
    pub async fn shell(
        &self,
        task: &Arc<TaskRecorder>,
        command: &str,
        git: Option<policy::GitClass>,
    ) -> Vec<String> {
        let writes = Writes::Anything {
            git,
            tips: BTreeSet::new(),
        };
        let recording = task.begin(writes, None).await.unwrap().unwrap();
        let status = std::process::Command::new("sh")
            .args(["-c", command])
            .current_dir(self.project.path())
            .status()
            .unwrap();
        assert!(status.success(), "{command}");
        recording.finish().await
    }

    /// One task that writes `files`.
    pub async fn did(&self, files: &[(&str, Option<&str>)]) -> Uuid {
        let task = self.task("task");
        self.edit(&task, files).await;
        task.close().await;
        task.checkpoint().await.unwrap().id
    }

    pub fn show(&self, id: Uuid, name: &str, path: &str) -> Vec<u8> {
        let output = std::process::Command::new("git")
            .args(["show", &format!("refs/crustly/{id}/{name}:{path}")])
            .current_dir(self.project.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{path}: {output:?}");
        output.stdout
    }

    fn paths_in(&self, id: Uuid, name: &str) -> String {
        let tree = format!("refs/crustly/{id}/{name}");
        self.project.git(&["ls-tree", "-r", "--name-only", &tree])
    }
}

/// AT-5, AT-6.
#[tokio::test]
async fn a_checkpoint_holds_every_file_and_changes_nothing() {
    let clean = Bench::new(Project::new(&[("a", "1\n")])).await;
    let before = clean.project.visible_state();
    let checkpoint = clean.git.checkpoint(clean.session, "").await.unwrap();
    assert_eq!(clean.project.visible_state(), before);
    assert_eq!(clean.show(checkpoint.id, "start", "a"), b"1\n");
    assert!(checkpoint.missing.is_empty());

    let bench = Bench::new(Project::new(&[
        ("staged", "1\n"),
        ("unstaged", "1\n"),
        ("gone", "1\n"),
        ("same", "1\n"),
    ]))
    .await;
    let project = &bench.project;
    project.write("staged", "2\n");
    project.git(&["add", "staged"]);
    project.write("staged", "3\r\n");
    project.write("unstaged", b"\xff\x00raw".as_slice());
    project.write("dir/new", "new\n");
    std::fs::remove_file(bench.abs("gone")).unwrap();
    let before = project.visible_state();
    let id = bench.git.checkpoint(bench.session, "x").await.unwrap().id;
    assert_eq!(project.visible_state(), before);
    assert_eq!(bench.show(id, "start", "staged"), b"3\r\n");
    assert_eq!(bench.show(id, "start", "unstaged"), b"\xff\x00raw");
    assert_eq!(bench.show(id, "start", "dir/new"), b"new\n");
    assert_eq!(
        bench.paths_in(id, "start"),
        "dir/new\nsame\nstaged\nunstaged"
    );
    // Nothing of it is lost to git's clean-up.
    project.git(&["gc", "-q", "--prune=now"]);
    assert_eq!(bench.show(id, "start", "dir/new"), b"new\n");
    let author = project.git(&[
        "log",
        "-1",
        "--format=%an <%ae>",
        &format!("refs/crustly/{id}/start"),
    ]);
    assert_eq!(author, "Crustly <crustly@localhost>");
}

/// AT-8: nothing of the repository's configuration runs.
#[cfg(unix)]
#[tokio::test]
async fn no_program_of_the_repository_runs() {
    let project = Project::new(&[("a", "1\n"), (".gitattributes", "a filter=evil\n")]);
    let evil = format!("touch {}/ran", project.path().display());
    let script = project.path().join(".git/evil.sh");
    std::fs::write(&script, format!("#!/bin/sh\n{evil}\n")).unwrap();
    let status = std::process::Command::new("chmod")
        .arg("+x")
        .arg(&script)
        .status();
    assert!(status.unwrap().success());
    project.git(&["config", "core.fsmonitor", script.to_str().unwrap()]);
    project.git(&["config", "filter.evil.clean", &evil]);
    project.git(&["config", "filter.evil.smudge", &evil]);
    let bench = Bench::new(project).await;
    bench.did(&[("a", Some("2\n"))]).await;
    bench.git.checkpoints().await.unwrap();
    assert!(!bench.project.path().join("ran").exists());
}

/// AT-10.
#[tokio::test]
async fn unusual_repositories() {
    // None: once told, and everything goes on.
    let dir = tempfile::tempdir().unwrap();
    let context = context().await;
    let session = session(&context).await;
    let root = dir.path().to_path_buf();
    let git = Arc::new(GitService::new(context.pool(), GitConfig::default(), root));
    for _ in 0..2 {
        let task = git.recorder(session, PlanStep::default(), "x");
        let writes = Writes::Files(vec![dir.path().join("a")]);
        assert!(task.begin(writes, None).await.unwrap().is_none());
    }
    assert_eq!(git.take_notices().len(), 1);

    let empty = Bench::new(Project::empty()).await;
    empty.project.write("mine", "1\n");
    let id = empty.did(&[("a", Some("1\n"))]).await;
    assert_eq!(empty.paths_in(id, "start"), "mine");
    let checkpoint = &empty.git.checkpoints().await.unwrap()[0].checkpoint;
    let name = "main".to_string();
    assert_eq!(checkpoint.head, HeadState::Unborn { name });

    let detached = Bench::new(Project::new(&[("a", "1\n")])).await;
    detached.project.git(&["checkout", "-q", "--detach"]);
    let checkpoint = detached.git.checkpoint(detached.session, "").await.unwrap();
    let commit = detached.project.head();
    assert_eq!(checkpoint.head, HeadState::Detached { commit });
}

/// AT-12.
#[tokio::test]
async fn what_is_not_captured_is_named() {
    let mut config = GitConfig::default();
    config.checkpoint.max_untracked_file = 1_000;
    let bench = Bench::with_config(Project::new(&[("a", "1\n")]), config).await;
    bench.project.write(".env", "x\n");
    bench.project.write("big.bin", vec![0u8; 5_000]);
    let checkpoint = bench.git.checkpoint(bench.session, "").await.unwrap();
    assert_eq!(checkpoint.missing.len(), 2, "{:?}", checkpoint.missing);
    assert!(checkpoint.missing[0].starts_with(".env "));
    assert!(checkpoint.missing[1].starts_with("big.bin "));
    assert_eq!(bench.paths_in(checkpoint.id, "start"), "a");
    // An edit tool's file is kept even then, but never a secret one.
    let id = bench
        .did(&[("big.bin", Some("small")), (".env", Some("y\n"))])
        .await;
    assert_eq!(bench.show(id, "before", "big.bin").len(), 5_000);
    let changes = bench.git.store.changes_of(id).await.unwrap();
    assert!(matches!(
        &changes[0].change.before,
        Content::NotKept { blob: Some(_), .. }
    ));
    assert_eq!(changes.len(), 2);
}

/// GIT-19, GIT-20: tools are certain, commands are observed.
#[cfg(unix)]
#[tokio::test]
async fn commands_are_recorded_by_comparison() {
    let project = Project::new(&[("clean", "1\n"), ("mine", "1\n"), ("gone", "1\n")]);
    project.write("mine", "user\n");
    project.write("untouched", "user\n");
    let bench = Bench::new(project).await;
    let task = bench.task("t");
    let notes = bench
        .shell(
            &task,
            "echo 2 > clean; echo 2 > mine; rm gone; echo new > new",
            None,
        )
        .await;
    assert!(notes.is_empty(), "{notes:?}");
    let id = task.checkpoint().await.unwrap().id;
    let changes = task.changes().await;
    let paths: Vec<&str> = changes.iter().map(|c| c.change.path.as_str()).collect();
    assert_eq!(paths, ["clean", "gone", "mine", "new"]);
    assert!(changes.iter().all(|c| c.change.source == Source::Shell));
    assert_eq!(changes[3].change.before, Content::Absent);
    assert_eq!(bench.show(id, "before", "clean"), b"1\n");
    assert_eq!(bench.show(id, "before", "gone"), b"1\n");
    assert_eq!(bench.show(id, "before", "mine"), b"user\n");

    // A later command leaves the first content in place.
    bench.shell(&task, "echo 3 > clean", None).await;
    assert_eq!(bench.show(id, "before", "clean"), b"1\n");
    // Back to the start: no change is left, but the row says so.
    bench.shell(&task, "echo 1 > clean", None).await;
    let changes = task.changes().await;
    assert!(changes[0].change.before.is(&changes[0].change.after));
}

/// Files that were ignored before are not taken for new ones.
#[cfg(unix)]
#[tokio::test]
async fn files_that_were_ignored_are_not_new() {
    let project = Project::new(&[(".gitignore", "build\n")]);
    project.write("build/out", "precious\n");
    let bench = Bench::new(project).await;
    let task = bench.task("t");
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    bench
        .shell(&task, "echo > .gitignore; echo x > build/new", None)
        .await;
    let changes = task.changes().await;
    let paths: Vec<&str> = changes.iter().map(|c| c.change.path.as_str()).collect();
    assert_eq!(paths, [".gitignore", "build/new"]);
    assert!(matches!(changes[1].change.before, Content::NotKept { .. }));
}

/// GIT-20: line endings as git checks them out, and external filters.
#[cfg(unix)]
#[tokio::test]
async fn clean_files_come_back_as_they_were_checked_out() {
    let project = Project::new(&[
        (".gitattributes", "*.crlf text eol=crlf\n*.big filter=lfs\n"),
        ("a.crlf", "1\n"),
        ("a.big", "1\n"),
    ]);
    std::fs::remove_file(project.path().join("a.crlf")).unwrap();
    project.git(&["checkout", "--", "a.crlf"]);
    assert_eq!(project.read("a.crlf").unwrap(), "1\r\n");
    let bench = Bench::new(project).await;
    let task = bench.task("t");
    bench
        .shell(&task, "echo 2 > a.crlf; echo 2 > a.big", None)
        .await;
    let id = task.checkpoint().await.unwrap().id;
    assert_eq!(bench.show(id, "before", "a.crlf"), b"1\r\n");
    let changes = task.changes().await;
    assert!(matches!(changes[0].change.before, Content::NotKept { .. }));
}

/// GIT-61, AT-50.
#[cfg(unix)]
#[tokio::test]
async fn unapproved_changes_of_references_are_reported() {
    use policy::GitClass;
    let project = Project::new(&[("a", "1\n")]);
    project.git(&["commit", "-qm", "second", "--allow-empty"]);
    project.git(&["branch", "side"]);
    let bench = Bench::new(project).await;
    let old = bench.project.head();
    let task = bench.task("t");
    let notes = bench.shell(&task, "git reset -q --hard HEAD~1", None).await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains(&format!("git branch recovered-{} {old}", &old[..10])));
    // Pinned, whatever git cleans up.
    let id = task.checkpoint().await.unwrap().id;
    let pinned = bench
        .project
        .git(&["rev-parse", &format!("refs/crustly/{id}/tips/0")]);
    assert_eq!(pinned, old);

    let commit = "git commit -q --allow-empty -m x";
    assert_eq!(bench.shell(&task, commit, None).await.len(), 1);
    let write = Some(GitClass::Write);
    assert!(bench.shell(&task, commit, write).await.is_empty());
    let destroys = "git commit -q --allow-empty -m x; git branch -q -D side";
    let notes = bench.shell(&task, destroys, write).await;
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("deleted side"));
    // The user's uncommitted work.
    bench.project.write("a", "user\n");
    let notes = bench.shell(&task, "git checkout -q -- a", None).await;
    assert!(notes[0].contains("uncommitted changes"), "{notes:?}");
}

/// GIT-17, GIT-18: a plan's steps share a checkpoint.
#[tokio::test]
async fn the_steps_of_a_plan_share_a_checkpoint() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let plan = Uuid::new_v4();
    let mut ids = BTreeSet::new();
    let steps = [Uuid::new_v4(), Uuid::new_v4()];
    for (n, task_id) in steps.into_iter().enumerate() {
        let step = PlanStep {
            plan_id: Some(plan),
            task_id: Some(task_id),
        };
        let task = bench.git.recorder(bench.session, step, "plan");
        bench
            .edit(&task, &[("a", Some(&format!("step {n}\n")))])
            .await;
        task.close().await;
        ids.insert(task.checkpoint().await.unwrap().id);
    }
    assert_eq!(ids.len(), 1);
    let id = *ids.first().unwrap();
    let changes = bench.git.store.changes_of(id).await.unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].plan_task_id, Some(steps[1]));
    assert!(!changes[0].change.broken);
    assert_eq!(bench.show(id, "before", "a"), b"1\n");
}

/// GIT-35: a commit between two steps of a plan ends what came before it.
#[tokio::test]
async fn a_plan_goes_on_from_what_was_committed() {
    use super::plan::{CommitClass, CommitResult, Verdict};
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("b", "1\n")])).await;
    let step = PlanStep {
        plan_id: Some(Uuid::new_v4()),
        task_id: None,
    };
    let task = bench.git.recorder(bench.session, step, "plan");
    bench.edit(&task, &[("a", Some("2\n"))]).await;
    task.close().await;
    let plan = bench.git.commit_plan(bench.session, None, Verdict::NotRun);
    let plan = plan.await.unwrap().unwrap();
    let message = message::Message::typed("feat: x").unwrap();
    let hash = plan.hash(&message);
    let done = bench.git.commit(&plan, &message, &hash);
    assert!(matches!(done.await.unwrap(), CommitResult::Done(_)));

    // The next step is another request; the same recorder may go on too.
    let next = bench.git.recorder(bench.session, step, "plan");
    for (task, text) in [(&next, "3\n"), (&task, "4\n")] {
        bench.edit(task, &[("a", Some(text))]).await;
        task.close().await;
        let plan = bench.git.commit_plan(bench.session, None, Verdict::NotRun);
        let plan = plan.await.unwrap().unwrap();
        assert_eq!(plan.files[0].class, CommitClass::Eligible);
    }
    let id = next.checkpoint().await.unwrap().id;
    assert_eq!(bench.show(id, "before", "a"), b"2\n");
    let preview = bench.git.undo_preview(bench.session, None).await;
    let preview = preview.unwrap().unwrap();
    let selected = preview.selected(false);
    bench.git.undo(&preview, &selected, false).await.unwrap();
    assert_eq!(bench.project.read("a").unwrap(), "2\n");
}

/// GIT-23: a background sub-agent goes on after its parent's answer.
#[tokio::test]
async fn background_work_keeps_the_working_tree_locked() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let free = || async { bench.git.lock_alone().await.unwrap().is_some() };
    // Whoever writes first: the parent, or the sub-agent after it.
    for parent_writes in [true, false] {
        let task = bench.task("x");
        if parent_writes {
            bench.edit(&task, &[("a", Some("2\n"))]).await;
            assert!(!free().await);
        }
        let (one, two) = (task.in_background(), task.in_background());
        task.close().await;
        bench.edit(&task, &[("b", Some("2\n"))]).await;
        assert!(!free().await);
        drop(one);
        assert!(!free().await);
        drop(two);
        assert!(free().await);
    }
}

/// A file that cannot be read makes a checkpoint partial, no more.
#[cfg(unix)]
#[tokio::test]
async fn an_unreadable_file_does_not_stop_the_work() {
    use std::os::unix::fs::PermissionsExt;
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    bench.project.write("locked", "x");
    let path = bench.abs("locked");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        eprintln!("skipped: root reads every file");
        return;
    }
    let task = bench.task("x");
    bench.edit(&task, &[("a", Some("2\n"))]).await;
    let notes = bench.shell(&task, "echo 3 > b", None).await;
    assert!(notes.is_empty(), "{notes:?}");
    task.close().await;
    let missing = task.checkpoint().await.unwrap().missing;
    assert!(
        missing[0].starts_with("locked (cannot be read"),
        "{missing:?}"
    );
    let recorded = task.changes().await;
    let paths: Vec<_> = recorded.iter().map(|c| c.change.path.as_str()).collect();
    assert_eq!(paths, ["a", "b"]);
    let preview = bench.git.undo_preview(bench.session, None).await;
    let preview = preview.unwrap().unwrap();
    let selected = preview.selected(true);
    bench.git.undo(&preview, &selected, false).await.unwrap();
    assert_eq!(bench.project.read("a").unwrap(), "1\n");
}

/// AT-24.
#[tokio::test]
async fn old_checkpoints_are_removed() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    bench.project.git(&["tag", "v1"]);
    let plan = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO plans (id, session_id, title, description, status, created_at, updated_at) \
         VALUES (?, ?, 't', 'd', 'InProgress', 0, 0)",
    )
    .bind(plan.to_string())
    .bind(bench.session.to_string())
    .execute(&bench.context.pool())
    .await
    .unwrap();
    let step = PlanStep {
        plan_id: Some(plan),
        task_id: None,
    };
    let planned = bench.git.recorder(bench.session, step, "plan");
    let first = planned.checkpoint_now().await.unwrap().id;
    planned.close().await;
    let mut last = first;
    for _ in 0..59 {
        last = bench.git.checkpoint(bench.session, "x").await.unwrap().id;
    }
    // One with no row, and too old.
    let orphan = Uuid::new_v4();
    let old = std::process::Command::new("git")
        .args(["commit-tree", "HEAD^{tree}", "-m", "x"])
        .env("GIT_COMMITTER_DATE", "2001-01-01T00:00:00Z")
        .current_dir(bench.project.path())
        .output()
        .unwrap();
    let old = String::from_utf8(old.stdout).unwrap();
    let name = format!("refs/crustly/{orphan}/start");
    bench.project.git(&["update-ref", &name, old.trim()]);
    let refs = || bench.project.git(&["for-each-ref", "refs/crustly"]);
    assert_eq!(refs().lines().count(), 61);

    let before = bench.project.visible_state();
    bench.git.startup().await.unwrap();
    let left = bench.git.checkpoints().await.unwrap();
    assert_eq!(left.len(), 50);
    assert!(left.iter().any(|c| c.checkpoint.id == first));
    assert!(left.iter().any(|c| c.checkpoint.id == last));
    assert_eq!(refs().lines().count(), 50);
    assert_eq!(bench.project.visible_state(), before);
}

/// A process that another thread starts holds a copy of every open file until
/// it runs its program. A lock that is given up must not wait for that.
#[cfg(unix)]
#[test]
fn a_starting_process_does_not_keep_the_lock() {
    use std::io::{Read, Write};
    use std::os::unix::process::CommandExt;
    let project = Project::new(&[("a", "1\n")]);
    let repo = Repo::open(project.path()).unwrap();
    let held = lock_worktree(&repo, false, Duration::ZERO).unwrap();
    // The process says that it is there, then waits to be told to go on.
    let (mut there, says) = std::io::pipe().unwrap();
    let (waits, go) = std::io::pipe().unwrap();
    let mut command = std::process::Command::new("true");
    // SAFETY: it only reads and writes pipes, and allocates nothing.
    unsafe {
        command.pre_exec(move || {
            (&says).write_all(&[1])?;
            (&waits).read_exact(&mut [0])
        });
    }
    let started = std::thread::spawn(move || command.status());
    there.read_exact(&mut [0]).unwrap();
    drop(held);
    let alone = lock_worktree(&repo, true, Duration::ZERO).unwrap();
    (&go).write_all(&[1]).unwrap();
    assert!(started.join().unwrap().unwrap().success());
    assert!(alone.is_some());
}

/// GIT-23: undo and commit wait for tasks, and tasks for them.
#[tokio::test]
async fn a_working_tree_is_locked_while_it_is_written() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let repo = Repo::open(bench.project.path()).unwrap();
    let now = Duration::ZERO;
    let task = bench.task("t");
    bench.edit(&task, &[("a", Some("2\n"))]).await;
    let other = bench.task("t");
    bench.edit(&other, &[("b", Some("2\n"))]).await;
    assert!(lock_worktree(&repo, true, now).unwrap().is_none());
    task.close().await;
    other.close().await;
    let alone = lock_worktree(&repo, true, now).unwrap();
    assert!(alone.is_some());
    assert!(lock_worktree(&repo, false, now).unwrap().is_none());
}

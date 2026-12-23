use super::super::tests::Bench;
use super::*;
use crate::config::GitConfig;
use crate::git::test_support::Repo as Project;
use crate::git::PlanStep;
use crate::llm::agent::edit_set::recorder::Writes;
use proptest::prelude::*;
use std::sync::Arc;

impl Bench {
    async fn preview(&self, to: Option<Uuid>) -> UndoPreview {
        let preview = self.git.undo_preview(self.session, to).await.unwrap();
        preview.expect("something to undo")
    }

    async fn undo(&self, to: Option<Uuid>, partial: bool) -> UndoReport {
        let preview = self.preview(to).await;
        let selected = preview.selected(false);
        self.git.undo(&preview, &selected, partial).await.unwrap()
    }

    fn text(&self, path: &str) -> Option<String> {
        self.project.read(path)
    }
}

/// AT-13, AT-16, GIT-33.
#[tokio::test]
async fn files_come_back_as_they_were() {
    let project = Project::new(&[("mine", "1\n"), ("gone", "1\n"), ("old", "1\n")]);
    project.write("mine", "user\n");
    let bench = Bench::new(project).await;
    let before = bench.project.visible_state();
    bench
        .did(&[
            ("mine", Some("crustly\n")),
            ("dir/new", Some("new\n")),
            ("gone", None),
            ("old", None),
            ("renamed", Some("1\n")),
        ])
        .await;
    let report = bench.undo(None, false).await;
    assert!(report.not_restored.is_empty(), "{report:?}");
    assert_eq!(report.restored.len(), 5);
    assert_eq!(bench.text("mine").unwrap(), "user\n");
    assert_eq!(bench.text("gone").unwrap(), "1\n");
    assert_eq!(bench.text("old").unwrap(), "1\n");
    assert!(bench.text("dir/new").is_none() && bench.text("renamed").is_none());
    // GIT-38.
    assert!(bench.project.path().join("dir").is_dir());
    assert_eq!(bench.project.visible_state(), before);
}

/// AT-7.
#[cfg(unix)]
#[tokio::test]
async fn bytes_modes_and_links_are_exact() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let project = Project::new(&[("crlf", "a\nb\n"), ("run.sh", "#!/bin/sh\n"), ("t", "1\n")]);
    project.git(&["config", "core.autocrlf", "true"]);
    let root = project.path().to_path_buf();
    project.write("crlf", "a\r\nb\r\n");
    project.write("bin", b"\x00\xff\r\n\x00".as_slice());
    let mode = |mode| std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(root.join("run.sh"), mode(0o755)).unwrap();
    symlink("t", root.join("link")).unwrap();
    let bench = Bench::new(project).await;
    let task = bench.task("t");
    let names = ["bin", "crlf", "link", "run.sh"];
    let paths = names.iter().map(|n| bench.project.path().join(n));
    // By path and not through the link, as `apply_patch` deletes.
    let top = resolve_in(".", bench.project.path());
    let paths = paths.map(|p| top.join(p.file_name().unwrap())).collect();
    let recording = task
        .begin(Writes::Files(paths), None)
        .await
        .unwrap()
        .unwrap();
    for name in names {
        std::fs::remove_file(root.join(name)).unwrap();
        bench.project.write(name, "crustly\n");
    }
    recording.finish().await;
    task.close().await;
    let report = bench.undo(None, false).await;
    assert_eq!(report.restored, names);
    assert_eq!(std::fs::read(root.join("crlf")).unwrap(), b"a\r\nb\r\n");
    assert_eq!(
        std::fs::read(root.join("bin")).unwrap(),
        b"\x00\xff\r\n\x00"
    );
    assert_eq!(
        std::fs::read_link(root.join("link")).unwrap(),
        Path::new("t")
    );
    let run = root.join("run.sh").metadata().unwrap();
    assert_eq!(run.permissions().mode() & 0o777, 0o755);
}

/// AT-14, AT-15, AT-17.
#[tokio::test]
async fn what_the_user_wrote_is_never_overwritten() {
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("b", "1\n"), ("c", "1\n")])).await;
    let two = Some("2\n");
    bench.did(&[("a", two), ("b", two), ("c", two)]).await;
    bench.project.write("b", "user\n");
    let preview = bench.preview(None).await;
    assert_eq!(preview.conflicts().count(), 1);
    let report = bench.undo(None, false).await;
    assert!(report.restored.is_empty());
    assert_eq!(report.not_restored.len(), 3);
    assert_eq!(bench.text("a").unwrap(), "2\n");
    let report = bench.undo(None, true).await;
    assert_eq!(report.restored, ["a", "c"]);
    assert_eq!(bench.text("a").unwrap(), "1\n");
    assert_eq!(bench.text("b").unwrap(), "user\n");

    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let task = bench.task("t");
    bench.edit(&task, &[("a", two)]).await;
    bench.project.write("a", "user\n");
    bench.edit(&task, &[("a", Some("3\n"))]).await;
    task.close().await;
    let preview = bench.preview(None).await;
    let (_, why) = preview.conflicts().next().unwrap();
    assert!(why.contains("between two"));
    assert!(bench.undo(None, true).await.restored.is_empty());
    assert_eq!(bench.text("a").unwrap(), "3\n");
}

/// AT-18.
#[tokio::test]
async fn a_file_that_changes_after_the_preview_is_left_alone() {
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("b", "1\n")])).await;
    bench.did(&[("a", Some("2\n")), ("b", Some("2\n"))]).await;
    let preview = bench.preview(None).await;
    bench.project.write("b", "user\n");
    let selected = preview.selected(false);
    let report = bench.git.undo(&preview, &selected, false).await.unwrap();
    assert!(report.restored.is_empty());
    let report = bench.git.undo(&preview, &selected, true).await.unwrap();
    assert_eq!(report.restored, ["a"]);
    assert_eq!(report.not_restored[0].0, "b");
    assert_eq!(bench.text("b").unwrap(), "user\n");
}

/// AT-19.
#[tokio::test]
async fn an_undo_can_be_undone() {
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("gone", "1\n")])).await;
    bench
        .did(&[("a", Some("2\n")), ("new", Some("n\n")), ("gone", None)])
        .await;
    for _ in 0..2 {
        bench.undo(None, false).await;
        assert_eq!(bench.text("a").unwrap(), "1\n");
        assert!(bench.text("new").is_none() && bench.text("gone").is_some());
        bench.undo(None, false).await;
        assert_eq!(bench.text("a").unwrap(), "2\n");
        assert_eq!(bench.text("new").unwrap(), "n\n");
        assert!(bench.text("gone").is_none());
    }
}

/// AT-20, GIT-30.
#[cfg(unix)]
#[tokio::test]
async fn observed_changes_are_not_selected() {
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("b", "1\n")])).await;
    let task = bench.task("t");
    bench.edit(&task, &[("a", Some("2\n"))]).await;
    bench.shell(&task, "echo 2 > b", None).await;
    task.close().await;
    let preview = bench.preview(None).await;
    assert!(preview.items[1].observed);
    assert_eq!(preview.selected(false).len(), 1);
    let all = preview.selected(true);
    assert_eq!(all.len(), 2);
    bench.git.undo(&preview, &all, false).await.unwrap();
    assert_eq!(bench.text("b").unwrap(), "1\n");
}

/// AT-21, and back over an undo.
#[tokio::test]
async fn several_tasks_are_undone_together() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let first = bench.did(&[("a", Some("2\n"))]).await;
    bench.did(&[("a", Some("3\n"))]).await;
    bench.undo(None, false).await;
    assert_eq!(bench.text("a").unwrap(), "2\n");
    bench.did(&[("a", Some("4\n"))]).await;
    bench.undo(Some(first), false).await;
    assert_eq!(bench.text("a").unwrap(), "1\n");
}

/// AT-22, the part of the service: the model is told once.
#[tokio::test]
async fn the_model_is_told_what_was_restored() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    bench.did(&[("a", Some("2\n"))]).await;
    let report = bench.undo(None, false).await;
    assert_eq!(report.files, [bench.abs("a")]);
    let told = bench.git.take_for_model();
    assert!(told.len() == 1 && told[0].contains("a. Read a file again"));
    assert!(bench.git.take_for_model().is_empty());
}

/// AT-23.
#[tokio::test]
async fn an_undo_that_was_killed_is_reported() {
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("b", "1\n"), ("c", "1\n")])).await;
    let repo = Repo::open(bench.project.path()).unwrap();
    let content = |text: &str| {
        bench.project.write("x", text);
        let content = repo.content("x", false).unwrap();
        std::fs::remove_file(bench.abs("x")).unwrap();
        json!(content)
    };
    let entry = |path: &str| json!({ "path": path, "from": content("1\n"), "to": content("2\n") });
    let detail = json!({ "paths": [entry("a"), entry("b"), entry("c")] });
    let store = bench.git.store();
    store
        .start_operation(OperationKind::Undo, None, repo.top(), &detail)
        .await
        .unwrap();
    bench.project.write("a", "2\n");
    bench.project.write("c", "3\n");
    let reports = bench.git.startup().await.unwrap();
    assert_eq!(reports.len(), 1);
    let lines: Vec<&str> = reports[0].lines().skip(1).map(str::trim).collect();
    assert_eq!(lines, ["a: done", "b: not done", "c: changed since"]);
    assert!(bench.git.startup().await.unwrap().is_empty());
}

/// GIT-34, GIT-35.
#[tokio::test]
async fn committed_changes_are_left_to_revert() {
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("b", "1\n")])).await;
    bench.did(&[("a", Some("2\n")), ("b", Some("2\n"))]).await;
    bench.project.git(&["commit", "-qm", "x", "a"]);
    let preview = bench.preview(None).await;
    assert_eq!(preview.committed, ["a"]);
    assert_eq!(preview.items.len(), 1);
    assert!(preview.head_moved.is_some());
    bench.undo(None, false).await;
    assert_eq!(bench.text("a").unwrap(), "2\n");
    assert_eq!(bench.text("b").unwrap(), "1\n");
}

/// What a permitted `git reset --hard` threw away comes back.
#[cfg(unix)]
#[tokio::test]
async fn discarded_work_of_the_user_comes_back() {
    use crate::git::policy::GitClass;
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    bench.project.write("a", "user\n");
    bench.project.write("new", "user\n");
    let task = bench.task("t");
    let destructive = Some(GitClass::Destructive);
    let command = "git reset -q --hard; git clean -fdq";
    bench.shell(&task, command, destructive).await;
    task.close().await;
    assert!(bench.text("new").is_none());
    let preview = bench.preview(None).await;
    assert!(preview.committed.is_empty());
    let all = preview.selected(true);
    bench.git.undo(&preview, &all, false).await.unwrap();
    assert_eq!(bench.text("a").unwrap(), "user\n");
    assert_eq!(bench.text("new").unwrap(), "user\n");
}

/// The user edits a file between two calls of a task, and a command then
/// throws that away.
#[cfg(unix)]
#[tokio::test]
async fn edits_made_during_a_task_come_back() {
    use crate::git::policy::GitClass;
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let step = PlanStep {
        plan_id: Some(Uuid::new_v4()),
        task_id: None,
    };
    let task = bench.git.recorder(bench.session, step, "t");
    bench.edit(&task, &[("a", Some("crustly\n"))]).await;
    for text in ["crustly\nfirst\n", "crustly\nsecond\n"] {
        bench.project.write("a", text);
        let asked = Some(GitClass::Destructive);
        bench.shell(&task, "git checkout -q -- a", asked).await;
        task.close().await;
        assert_eq!(bench.text("a").unwrap(), "1\n");
        let preview = bench.preview(None).await;
        assert!(preview.items[0].yours);
        assert!(preview.to_string().contains("to your edits"));
        assert!(preview.selected(false).is_empty());
        let id = task.checkpoint().await.unwrap().id;
        assert_eq!(bench.show(id, "edits", "a"), text.as_bytes());
    }
    // Both are reachable, whatever git cleans up.
    let id = task.checkpoint().await.unwrap().id;
    let log = format!("refs/crustly/{id}/edits");
    let shown = bench.project.git(&["log", "-p", "--format=", &log]);
    assert!(shown.contains("+first") && shown.contains("+second"));
    let preview = bench.preview(None).await;
    let all = preview.selected(true);
    bench.git.undo(&preview, &all, false).await.unwrap();
    assert_eq!(bench.text("a").unwrap(), "crustly\nsecond\n");

    // Without permission, the user hears of it at once.
    let task = bench.task("t");
    bench.edit(&task, &[("a", Some("crustly\n"))]).await;
    bench.project.write("a", "mine\n");
    let notes = bench.shell(&task, "git checkout -q -- a", None).await;
    assert!(notes[0].contains("discarded"), "{notes:?}");
}

/// GIT-35: going back over a commit stops at what it holds.
#[tokio::test]
async fn undo_does_not_go_back_past_a_commit() {
    use crate::git::plan::{CommitResult, Verdict};
    // Committed with `/git commit`, or by the user.
    for ours in [true, false] {
        let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
        let first = bench.did(&[("a", Some("2\n"))]).await;
        if ours {
            let plan = bench.git.commit_plan(bench.session, None, Verdict::NotRun);
            let plan = plan.await.unwrap().unwrap();
            let message = crate::git::message::Message::typed("feat: x").unwrap();
            let hash = plan.hash(&message);
            let done = bench.git.commit(&plan, &message, &hash).await.unwrap();
            assert!(matches!(done, CommitResult::Done(_)));
        } else {
            bench.project.git(&["commit", "-qam", "x"]);
        }
        bench.did(&[("a", Some("3\n"))]).await;
        assert_eq!(bench.preview(Some(first)).await.committed, ["a"]);
        bench.undo(Some(first), false).await;
        assert_eq!(bench.text("a").unwrap(), "2\n");
    }
}

/// A plan that goes on after part of it was undone starts afresh.
#[cfg(unix)]
#[tokio::test]
async fn a_plan_goes_on_after_a_partial_undo() {
    use crate::git::plan::{CommitClass, Verdict};
    let bench = Bench::new(Project::new(&[("a", "1\n"), ("lock", "1\n")])).await;
    let step = PlanStep {
        plan_id: Some(Uuid::new_v4()),
        task_id: None,
    };
    let recorder = || bench.git.recorder(bench.session, step, "plan");
    let task = recorder();
    bench.edit(&task, &[("a", Some("2\n"))]).await;
    bench.shell(&task, "echo 2 > lock", None).await;
    task.close().await;
    let report = bench.undo(None, false).await;
    assert_eq!(report.restored, ["a"]);

    let task = recorder();
    bench.edit(&task, &[("a", Some("3\n"))]).await;
    task.close().await;
    let plan = bench.git.commit_plan(bench.session, None, Verdict::NotRun);
    let plan = plan.await.unwrap().unwrap();
    assert_eq!(plan.files[0].path, "a");
    assert_eq!(plan.files[0].class, CommitClass::Eligible);
    bench.undo(None, false).await;
    assert_eq!(bench.text("a").unwrap(), "1\n");
}

/// AT-39, GIT-23, GIT-24.
#[tokio::test]
async fn sessions_and_working_trees_are_apart() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    bench.did(&[("a", Some("2\n"))]).await;
    let other = crate::llm::agent::test_support::session(&bench.context).await;
    let task = bench.git.recorder(other, PlanStep::default(), "other");
    bench.edit(&task, &[("a", Some("3\n"))]).await;
    // While a task runs, nothing is undone.
    let preview = bench.preview(None).await;
    assert_eq!(preview.conflicts().count(), 1);
    task.close().await;
    assert!(bench.undo(None, true).await.restored.is_empty());

    let linked = tempfile::tempdir().unwrap();
    let linked = linked.path().join("w");
    let path = linked.to_str().unwrap();
    bench.project.git(&["worktree", "add", "-q", path]);
    let there = Arc::new(GitService::new(
        bench.context.pool(),
        GitConfig::default(),
        linked.clone(),
    ));
    assert!(there.checkpoints().await.unwrap().is_empty());
    let task = there.recorder(bench.session, PlanStep::default(), "linked");
    let writes = Writes::Files(vec![resolve_in("a", &linked)]);
    let recording = task.begin(writes, None).await.unwrap().unwrap();
    std::fs::write(linked.join("a"), "there\n").unwrap();
    recording.finish().await;
    // Its own lock: a task there does not stop an undo here.
    bench.project.write("a", "2\n");
    bench.undo(None, false).await;
    assert_eq!(bench.text("a").unwrap(), "1\n");
    assert_eq!(
        std::fs::read_to_string(linked.join("a")).unwrap(),
        "there\n"
    );
    task.close().await;
}

#[tokio::test]
async fn nothing_is_undone_while_a_task_runs() {
    let bench = Bench::new(Project::new(&[("a", "1\n")])).await;
    let task = bench.task("t");
    bench.edit(&task, &[("a", Some("2\n"))]).await;
    let preview = bench.preview(None).await;
    let selected = preview.selected(false);
    let result = bench.git.undo(&preview, &selected, false);
    let error = result.await.unwrap_err();
    assert!(error.to_string().contains("a task is running"));
    task.close().await;
}

/// GIT-36.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_that_became_a_link_is_a_conflict() {
    let bench = Bench::new(Project::new(&[("d/a", "1\n")])).await;
    bench.did(&[("d/a", Some("2\n"))]).await;
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("a"), "2\n").unwrap();
    std::fs::remove_dir_all(bench.project.path().join("d")).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), bench.project.path().join("d")).unwrap();
    let report = bench.undo(None, true).await;
    assert!(report.restored.is_empty());
    assert!(report.not_restored[0].1.contains("link"), "{report:?}");
    let text = std::fs::read_to_string(elsewhere.path().join("a")).unwrap();
    assert_eq!(text, "2\n");
}

proptest! {
    /// For any writes by the user and Crustly, undo restores the content
    /// before Crustly's first write or reports a conflict, and never drops
    /// what the user wrote.
    #[test]
    fn undo_restores_or_refuses(
        start in 0u8..4,
        writes in prop::collection::vec((any::<bool>(), 0u8..4), 1..12),
    ) {
        let content = |n: u8| match n {
            0 => Content::Absent,
            n => Content::File { blob: n.to_string(), executable: false },
        };
        let mut file = start;
        let mut change: Option<Change> = None;
        // What Crustly overwrote that the user had written after Crustly.
        let mut overwrote_user = false;
        let mut users = false;
        for (by_user, value) in writes {
            if by_user {
                users = change.is_some() && value != file;
                file = value;
                continue;
            }
            let next = Change {
                path: "a".into(),
                before: content(file),
                after: content(value),
                source: Source::Tool,
                broken: false,
                discarded: None,
            };
            let left = change.as_ref().map(|c| c.after.clone());
            overwrote_user |= users && left.is_some_and(|l| l != content(file));
            users = false;
            file = value;
            change = Some(match change {
                Some(earlier) => earlier.then(next),
                None => next,
            });
        }
        let Some(change) = change else { return Ok(()) };
        let now = content(file);
        match undo_step(&change, &now) {
            UndoStep::Nothing => prop_assert_eq!(&now, &change.before),
            UndoStep::Conflict(_) => {}
            UndoStep::Write(to) => {
                prop_assert_eq!(&to, &change.before);
                prop_assert_eq!(&now, &change.after);
                prop_assert!(!overwrote_user);
            }
            UndoStep::Delete => {
                prop_assert_eq!(&change.before, &Content::Absent);
                prop_assert_eq!(&now, &change.after);
                prop_assert!(!overwrote_user);
            }
        }
    }
}

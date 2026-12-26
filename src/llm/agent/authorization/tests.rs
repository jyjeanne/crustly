use super::*;
use crate::plan::PlanTask;
use serde_json::json;
use ExecutionAuthorization as Auth;
use FileOperation::{Create, Delete, Modify};
use Operation::{Destructive, Other, PlannedEdit, UnplannedEdit};

fn scope(root: &Path, files: &[(&str, FileOperation)]) -> Arc<EditScope> {
    let mut plan = PlanDocument::new(uuid::Uuid::new_v4(), "t".into(), "d".into());
    for (path, operation) in files {
        let mut task = PlanTask::new(1, "t".into(), "d".into(), crate::plan::TaskType::Edit);
        task.files.push(PlannedFile {
            path: path.to_string(),
            operation: *operation,
            base_sha256: None,
        });
        plan.add_task(task);
    }
    assert!(
        EditScope::of_plan(&plan, "h", root).is_none(),
        "not approved"
    );
    plan.approve();
    Arc::new(EditScope::of_plan(&plan, "h", root).unwrap())
}

/// AT-34: every cell of the table in §7.5.
#[test]
fn destructive_powershell_is_recognised() {
    let class = |command: &str| {
        classify(
            "powershell",
            &serde_json::json!({ "command": command }),
            &RunAuthority::Chat,
            Path::new("/nowhere"),
            &Default::default(),
        )
    };
    for command in [
        r"Remove-Item -Recurse C:\work",
        r"cd C:\work\; Remove-Item a",
        r#"cd "C:\my work\"; del a"#,
        "Get-ChildItem *.log | ForEach-Object { Remove-Item $_ }",
        "gci | % { ri $_ }",
        "if (Test-Path a) { rm a }",
        "Write-Output (Remove-Item a)",
        "Remove`-Item a",
        "Get-Item a |`\n  Remove-Item",
        "Write-Output \"$(Remove-Item a)\"",
        "git reset --hard",
        // Behind an assignment.
        "$null = Remove-Item a",
        "$null=Remove-Item a",
        "[void]$x = Remove-Item a",
        "$log += Remove-Item a -Verbose",
        "$h['a'].b, $c = Remove-Item a",
        "$env:X = Remove-Item a",
        "${my var} = (Remove-Item a)",
        "return Remove-Item a",
        ". Remove-Item a",
    ] {
        assert_eq!(class(command), Operation::Destructive, "{command}");
    }
    for command in [
        "cargo test",
        "$out = cargo test; $out",
        "$text = 'Remove-Item a'",
        r".\mvnw.cmd -q test",
        "Get-ChildItem -Recurse | Select-String 'TODO'",
        "if ($?) { python -m pytest }",
        "Write-Output 'Remove-Item a'",
    ] {
        assert_eq!(class(command), Operation::Other, "{command}");
    }
}

#[test]
fn the_authorization_table() {
    let scope = scope(Path::new("/nowhere"), &[]);
    let plan = RunAuthority::Plan(scope.clone());
    let proposal = RunAuthority::Proposal(scope);
    let chat = RunAuthority::Chat;
    use PlanExecMode::{AutoPlan, FullAuto, Interactive};
    let ask = Gate::Ask;
    let run = Gate::Run;
    // Authority and mode; then for (operation, in allow_bash): planned edit,
    // other edit, destructive, destructive listed, other, other listed.
    let rows = [
        (
            "interactive",
            &chat,
            Interactive,
            [ask, ask, ask, run, ask, run],
        ),
        (
            "interactive",
            &plan,
            Interactive,
            [ask, ask, ask, run, ask, run],
        ),
        (
            "interactive",
            &chat,
            AutoPlan,
            [ask, ask, ask, run, ask, run],
        ),
        (
            "automatic plan",
            &plan,
            AutoPlan,
            [run, ask, ask, run, ask, run],
        ),
        (
            "approved proposal",
            &proposal,
            Interactive,
            [run, ask, ask, ask, ask, run],
        ),
        (
            "approved proposal",
            &proposal,
            AutoPlan,
            [run, ask, ask, ask, ask, run],
        ),
        (
            "approved proposal",
            &proposal,
            FullAuto,
            [run, ask, ask, ask, run, run],
        ),
        ("unattended", &chat, FullAuto, [run; 6]),
        ("unattended", &plan, FullAuto, [run; 6]),
    ];
    for (name, authority, mode, expected) in rows {
        let auth = Auth::resolve(authority, &mode);
        assert_eq!(auth.name(), name);
        let calls = [
            (PlannedEdit, false),
            (UnplannedEdit, false),
            (Destructive, false),
            (Destructive, true),
            (Other, false),
            (Other, true),
        ];
        for ((op, trusted), expected) in calls.into_iter().zip(expected) {
            assert_eq!(
                gate(&auth, op, trusted),
                expected,
                "{name}, {mode:?}, {op:?}, trusted: {trusted}"
            );
        }
    }
}

/// AT-10, and what a write does to a file.
#[test]
fn edits_are_compared_with_the_scope() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.rs"), "one\ntwo\n").unwrap();
    std::fs::write(root.join("old.rs"), "x").unwrap();
    std::fs::write(root.join("taken.rs"), "x").unwrap();
    let authority = RunAuthority::Proposal(scope(
        root,
        &[
            ("a.rs", Modify),
            ("new/b.rs", Create),
            ("taken.rs", Create),
            ("old.rs", Delete),
        ],
    ));
    let of = |tool: &str, input: Value| classify(tool, &input, &authority, root, &HashSet::new());
    let write = |path: &str| json!({"path": path, "content": "text"});

    assert_eq!(of("write_file", write("a.rs")), PlannedEdit);
    assert_eq!(of("write_file", write("./x/../a.rs")), PlannedEdit);
    assert_eq!(
        of(
            "edit_file",
            json!({"file_path": "a.rs", "old_string": "one", "new_string": "1"})
        ),
        PlannedEdit
    );
    assert_eq!(
        of(
            "write_file",
            write(&root.join("a.rs").display().to_string())
        ),
        PlannedEdit
    );
    assert_eq!(of("write_file", write("new/b.rs")), PlannedEdit);
    assert_eq!(of("write_file", write("other.rs")), UnplannedEdit);
    assert_eq!(of("write_file", write("../a.rs")), UnplannedEdit);
    assert_eq!(of("write_file", json!({"content": "x"})), UnplannedEdit);
    assert_eq!(
        of(
            "write_file",
            json!({"path": "a.rs", "file_path": "z.rs", "content": "x"})
        ),
        UnplannedEdit
    );
    assert_eq!(of("write_file", write("old.rs")), UnplannedEdit);
    assert_eq!(of("apply_patch", json!({"patch": "a.rs"})), UnplannedEdit);
    assert_eq!(of("http_request", json!({})), Other);

    // Destructive writes.
    assert_eq!(of("write_file", write("taken.rs")), Destructive);
    let created = HashSet::from([resolve_in("taken.rs", root)]);
    assert_eq!(
        classify("write_file", &write("taken.rs"), &authority, root, &created),
        PlannedEdit
    );
    assert_eq!(
        of("write_file", json!({"path": "a.rs", "content": " \n"})),
        Destructive
    );
    assert_eq!(
        of(
            "edit_file",
            json!({"path": "a.rs", "operation": "delete_lines",
            "start_line": 0, "end_line": 1})
        ),
        Destructive
    );
    assert_eq!(
        of(
            "edit_file",
            json!({"path": "a.rs", "operation": "delete_lines",
            "start_line": 0, "end_line": 0})
        ),
        PlannedEdit
    );

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("a.rs"), root.join("link.rs")).unwrap();
        assert_eq!(of("write_file", write("link.rs")), PlannedEdit);
    }

    // Without an approval, no edit is a planned one.
    assert_eq!(
        classify(
            "write_file",
            &write("a.rs"),
            &RunAuthority::Chat,
            root,
            &HashSet::new()
        ),
        UnplannedEdit
    );
}

#[test]
fn the_widest_operation_on_a_file_counts() {
    let root = Path::new("/nowhere");
    let scope = scope(
        root,
        &[("a", Delete), ("a", Create), ("b", Modify), ("b", Delete)],
    );
    assert_eq!(scope.operation(&resolve_in("a", root)), Some(Create));
    assert_eq!(scope.operation(&resolve_in("b", root)), Some(Modify));
    assert_eq!(scope.approved_sha256(), "h");
}

#[test]
fn destructive_commands_are_recognised() {
    for command in [
        "rm a.rs",
        "/bin/rm -rf target",
        "\\rm a",
        "'rm' a",
        "rmdir x",
        "mv a b",
        "truncate -s 0 a",
        "cd src && rm a",
        "cargo build; rm a",
        "true || rm a",
        "ls\nrm a",
        "(rm a)",
        "{ rm a; }",
        "if true; then rm a; fi",
        "FOO=1 rm a",
        "sudo -u root rm a",
        "env -i A=b rm a",
        "timeout 10 rm a",
        "ls | xargs -n 1 rm",
        "sh -c 'rm a'",
        "bash -lc \"cd x && rm a\"",
        "eval rm a",
        "echo $(rm a)",
        "echo \"$(rm a)\"",
        "echo `rm a`",
        "find . -name '*.o' -delete",
        "find . -exec rm {} +",
        "fd -e o -x rm",
        "rsync -a --delete a/ b/",
        "git reset --hard",
        "git reset --hard HEAD~1",
        "git clean -fd",
        "git -C sub clean -fdx",
        "git -c core.x=y clean -f",
        "git checkout -- a.rs",
        "git checkout .",
        "git checkout HEAD a.rs",
        "git checkout src/lib.rs",
        "git checkout main",
        "git checkout --pathspec-from-file=list",
        "git checkout -f main",
        "git restore a.rs",
        "git restore --staged --worktree a.rs",
        "git push --force",
        "git push -f origin main",
        "git push --force-with-lease=main",
        "git push origin +main",
        "git push origin --delete x",
        "git rm a.rs",
        "git branch -D x",
        "git stash drop",
        "git push origin main",
        "git reset HEAD a.rs",
        "Remove-Item -Recurse a",
        "remove-item a",
        "del a",
        "Clear-Content a",
        "Get-ChildItem | Remove-Item",
        "powershell -Command \"Remove-Item a\"",
        "cmd /c del a",
    ] {
        assert!(is_destructive_command(command), "{command}");
    }
    for command in [
        "",
        "ls -la",
        "cargo test --lib",
        "cargo run -- rm",
        "echo rm",
        "echo 'a; rm b'",
        "grep -rn \"rm \" src",
        "git status",
        "git log --format=%H",
        "git diff -- a.rs",
        "git checkout -b topic main",
        "git checkout",
        "git switch main",
        "git clean -nfd",
        "git branch -a",
        "git stash",
        "git commit -m 'rm the old code'",
        "find . -name rm",
        "bash scripts/run.sh",
        "mkdir -p x{1,2}",
        "cargo build 2>&1 | tail -5",
    ] {
        assert!(!is_destructive_command(command), "{command}");
    }
}

/// AT-27 of docs/tui-redesign.md: the sentence on the Plan and Proposal
/// screens says what `gate` does, and nothing about git.
#[test]
fn the_sentence_agrees_with_the_gate() {
    use PlanExecMode::{AutoPlan, FullAuto, Interactive};
    let scope = scope(Path::new("/nowhere"), &[]);
    let operations = [
        (PlannedEdit, "edits to these files"),
        (UnplannedEdit, "other edits"),
        (Destructive, "destructive operations"),
        (Other, "other commands"),
    ];
    for (approving, authority) in [
        (Approving::Plan, RunAuthority::Plan(scope.clone())),
        (Approving::Proposal, RunAuthority::Proposal(scope)),
    ] {
        for mode in [Interactive, AutoPlan, FullAuto] {
            let auth = Auth::resolve(&authority, &mode);
            let says = what_asks(approving, &mode, false);
            // Without a doubt: `git_gate` asks in every mode.
            assert!(says.ends_with("Destructive git always asks."));
            let asks: Vec<_> = operations
                .iter()
                .map(|(op, _)| gate(&auth, *op, false) == Gate::Ask)
                .collect();
            if asks.iter().all(|asks| *asks) {
                assert!(says.contains("every edit and command asks"), "{says}");
            } else if !asks.contains(&true) {
                assert!(says.contains("every edit and command runs"), "{says}");
            } else {
                let (run, ask) = says.split_once("Asks: ").unwrap();
                for ((_, name), asks) in operations.iter().zip(asks) {
                    assert_eq!(ask.contains(name), asks, "{name}: {says}");
                    assert_eq!(run.contains(name), !asks, "{name}: {says}");
                }
            }

            // A command in `allow_bash`.
            let says = what_asks(approving, &mode, true);
            let runs = |op| gate(&auth, op, true) == Gate::Run;
            let spared = [Destructive, Other]
                .into_iter()
                .any(|op| runs(op) && gate(&auth, op, false) == Gate::Ask);
            assert_eq!(says.contains("allow_bash run"), spared, "{says}");
            let unless = spared && !runs(Destructive);
            assert_eq!(says.contains("unless destructive"), unless, "{says}");
        }
    }
}

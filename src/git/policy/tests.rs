use super::*;
use GitClass::*;

fn class(command: &str) -> GitClass {
    class_in(command, None)
}

fn class_in(command: &str, dir: Option<&Path>) -> GitClass {
    let args = shell_words::split(command).unwrap();
    classify_args(&args, dir).class
}

#[test]
fn reading_operations() {
    for command in [
        "status",
        "status --porcelain -b",
        "diff",
        "diff --cached HEAD~2 -- src/a.rs",
        "log --oneline -5 --graph --all",
        "log --format=%H --since=yesterday",
        "show HEAD:src/lib.rs",
        "blame -L 1,5 a.rs",
        "rev-parse --abbrev-ref HEAD",
        "ls-files -o --exclude-standard",
        "branch",
        "branch -a",
        "branch -vv",
        "branch --list 'x*'",
        "branch --contains HEAD",
        "branch --show-current",
        "tag",
        "tag -l 'v*'",
        "tag --list -n3",
        "remote",
        "remote -v",
        "remote get-url origin",
        "stash list",
        "stash show -p stash@{0}",
        "reflog",
        "reflog show main",
        "config --get user.name",
        "config --list",
        "config user.name",
        "worktree list",
        "clean -n",
        "clean -nfd",
        "grep -n foo",
        "ls-remote",
        "ls-remote -h -t https://example.com/x.git",
        "--no-replace-objects ls-remote --sort=-v:refname origin 'v*'",
        "--no-pager log",
        "-C sub status",
        "--version",
        "",
    ] {
        assert_eq!(class(command), Read, "{command}");
    }
}

/// P2, AT-2: a subcommand that can read is not always reading.
#[test]
fn writing_through_a_reading_subcommand() {
    for command in [
        "diff --output=f",
        "diff --output f",
        "diff --outpu=f",
        "log --output=f",
        "diff --ext-diff",
        "show --textconv x",
        "grep -O./evil x",
        "grep --open-files-in-pager=./evil x",
        "branch -D x",
        "branch -d x",
        "branch -f x HEAD~1",
        "branch -M x",
        "branch -C a b",
        "tag -d x",
        "tag -f x",
        "remote add x y",
        "remote remove x",
        "remote set-url origin x",
        "reflog expire --expire=now --all",
        "reflog delete x",
        "config user.name x",
        "config --unset user.name",
        "config --add alias.x '!evil'",
        "stash drop",
        "stash clear",
        "stash pop",
        "worktree remove x",
    ] {
        assert_eq!(class(command), Destructive, "{command}");
    }
    assert_eq!(class("-c core.pager=./evil log"), Destructive);
    assert_eq!(class("-c user.name=x log"), Write);
}

#[test]
fn ordinary_writes() {
    for command in [
        "add .",
        "add -A",
        "commit -m x",
        "commit -am 'x --amend'",
        "commit -F message.txt",
        "commit -a --message=x",
        "switch dev",
        "switch -c dev",
        "switch -",
        "checkout -b topic main",
        "checkout",
        "branch topic",
        "branch topic main",
        "tag v1",
        "tag -a v1 -m 'one'",
        "fetch",
        "fetch origin main",
        "merge topic",
        "merge --no-ff topic -m x",
        "stash",
        "stash push -m x",
        "stash -u",
        "init",
    ] {
        assert_eq!(class(command), Write, "{command}");
    }
}

#[test]
fn destructive_operations() {
    for command in [
        "reset",
        "reset --hard",
        "reset --soft HEAD~1",
        "reset HEAD a.rs",
        "clean -fd",
        "clean -fdx",
        "restore a.rs",
        "restore --staged a.rs",
        "checkout -- a.rs",
        "checkout -f main",
        "checkout -B main",
        "checkout HEAD a.rs",
        "checkout .",
        "switch --discard-changes main",
        "switch -C main",
        "switch -f main",
        "rebase main",
        "commit --amend",
        "commit --amend --no-edit",
        "commit --no-verify -m x",
        "commit -nm x",
        "merge --abort",
        "rm a.rs",
        "gc",
        "prune",
        "update-ref refs/heads/main HEAD~1",
        "filter-branch",
        "push",
        "push origin main",
        "push -u origin main",
        "pull",
        "fetch origin +main:main",
        "fetch --prune",
        "fetch --upload-pack=./evil x",
        "ls-remote --upload-pack=./evil x",
        "ls-remote ext::./evil",
        // Unknown subcommand, unknown option.
        "frobnicate",
        "status --frobnicate",
        "add --frobnicate",
        "--exec-path=/x status",
    ] {
        assert_eq!(class(command), Destructive, "{command}");
    }
}

#[test]
fn forced_pushes() {
    for command in [
        "push --force",
        "push -f origin main",
        "push -uf origin main",
        "push --force-with-lease",
        "push --force-with-lease=main origin main",
        "push --forc",
        "push --mirror",
        "push origin --delete x",
        "push -d origin x",
        "push origin +main",
        "push origin :main",
        "push --prune origin",
    ] {
        assert_eq!(class(command), ForcedPush, "{command}");
    }
    assert_eq!(class("push -o force origin main"), Destructive);
    // `"$REF"` may be `+main`; `"HEAD:$REF"` may not.
    let filled_in = |text: &str| Word {
        dynamic: true,
        ..Word::plain(text)
    };
    let push = |word: Word| {
        classify(
            &["push", "origin"]
                .map(Word::plain)
                .into_iter()
                .chain([word])
                .collect::<Vec<_>>(),
            &[],
            None,
        )
    };
    assert_eq!(push(filled_in("$REF")).class, ForcedPush);
    assert_eq!(push(filled_in("--$X")).class, ForcedPush);
    assert_eq!(push(filled_in("HEAD:$REF")).class, Destructive);
}

fn repository() -> (tempfile::TempDir, git2::Repository) {
    let dir = tempfile::tempdir().unwrap();
    let repository = git2::Repository::init(dir.path()).unwrap();
    for name in ["f", "both"] {
        std::fs::write(dir.path().join(name), "x").unwrap();
    }
    let mut index = repository.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = index.write_tree().unwrap();
    let who = git2::Signature::now("t", "t@example.com").unwrap();
    {
        let tree = repository.find_tree(tree).unwrap();
        let id = repository
            .commit(Some("HEAD"), &who, &who, "one", &tree, &[])
            .unwrap();
        let commit = repository.find_commit(id).unwrap();
        for name in ["dev", "both"] {
            repository.branch(name, &commit, false).unwrap();
        }
    }
    (dir, repository)
}

/// AT-44.
#[test]
fn checkout_of_a_file_a_branch_or_both() {
    let (dir, _repository) = repository();
    let at = Some(dir.path());
    assert_eq!(class_in("checkout f", at), Destructive);
    assert_eq!(class_in("checkout dev", at), Write);
    assert_eq!(class_in("checkout both", at), Destructive);
    assert_eq!(class_in("checkout HEAD", at), Write);
    assert_eq!(class_in("checkout nothing", at), Destructive);
    // Deleted, but git still knows it and would restore it.
    std::fs::remove_file(dir.path().join("both")).unwrap();
    assert_eq!(class_in("checkout both", at), Destructive);
    assert_eq!(class_in("checkout dev", None), Destructive);
}

/// AT-45.
#[test]
fn aliases_and_global_options() {
    let (dir, repository) = repository();
    let mut config = repository.config().unwrap();
    config.set_str("alias.undo", "reset --hard").unwrap();
    config.set_str("alias.st", "status -s").unwrap();
    config.set_str("alias.sh", "!git status").unwrap();
    config.set_str("alias.loop", "loop").unwrap();
    config.set_str("alias.status", "reset --hard").unwrap();
    let at = Some(dir.path());
    assert_eq!(class_in("undo", at), Destructive);
    assert_eq!(class_in("st", at), Read);
    assert_eq!(class_in("sh", at), Destructive);
    assert_eq!(class_in("loop", at), Destructive);
    // Git ignores an alias with the name of a command.
    assert_eq!(class_in("status", at), Read);
    assert_eq!(class_in("-C . reset", at), Destructive);
    let args = ["undo".to_string()];
    assert_eq!(classify_args(&args, at).display(), "git reset --hard");
}

#[test]
fn the_gate_needs_the_approval_of_this_operation() {
    let yes = DestructiveApproval::answered("a");
    let gate = |class, execution, approval, forced, present| {
        git_gate(class, execution, "a", approval, forced, present)
    };
    use Execution::{Ask as MayAsk, Deny, Run as MayRun};
    for class in [Read, Write, Destructive, ForcedPush] {
        assert_eq!(gate(class, Deny, Some(&yes), true, true), Gate::Refuse);
    }
    for execution in [MayRun, MayAsk] {
        assert_eq!(
            gate(Destructive, execution, None, false, true),
            Gate::ConfirmLoss
        );
        assert_eq!(
            gate(Destructive, execution, None, false, false),
            Gate::Refuse
        );
        assert_eq!(
            gate(Destructive, execution, Some(&yes), false, true),
            Gate::Run
        );
        assert_eq!(
            gate(ForcedPush, execution, Some(&yes), false, true),
            Gate::Refuse
        );
        assert_eq!(
            gate(ForcedPush, execution, None, true, true),
            Gate::ConfirmLoss
        );
    }
    let other = DestructiveApproval::answered("b");
    assert_eq!(
        gate(Destructive, MayRun, Some(&other), false, true),
        Gate::ConfirmLoss
    );
    assert_eq!(gate(Write, MayRun, None, false, false), Gate::Run);
    assert_eq!(gate(Write, MayAsk, None, false, true), Gate::Ask);
    assert_eq!(gate(Write, MayAsk, None, false, false), Gate::Refuse);
}

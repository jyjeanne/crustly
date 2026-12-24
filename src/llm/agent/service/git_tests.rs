//! Git operations in whole requests, with the real shell tool and git
//! (docs/git-checkpoints.md §13).

use super::*;
use crate::git::test_support::Repo;
use crate::llm::agent::authorization::EditScope;
use crate::llm::agent::test_support::*;
use crate::llm::tools::sandbox::BashCommandAllowlist;
use crate::plan::FileOperation::Modify;
use std::sync::Mutex;

/// What to do with one prompt.
type Reply = Box<dyn FnMut(&ToolApprovalInfo) -> bool + Send>;

struct Setup {
    mode: PlanExecMode,
    reply: Option<Reply>,
    authority: RunAuthority,
    read_only: bool,
    background: bool,
    config: crate::config::GitConfig,
    checkpoints: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            mode: PlanExecMode::FullAuto,
            reply: Some(Box::new(|_| true)),
            authority: RunAuthority::default(),
            read_only: false,
            background: false,
            config: Default::default(),
            checkpoints: false,
        }
    }
}

struct Ran {
    /// The prompts, with their warnings.
    asked: Vec<(String, Option<String>)>,
    response: AgentResponse,
    model: Arc<Scripted>,
    git: Arc<GitService>,
}

/// Run `commands` one after the other with `allow_bash = ["git"]`.
async fn run(repo: &Repo, setup: Setup, commands: &[&str]) -> Ran {
    say(repo, setup, commands.iter().map(|c| bash(c)).collect()).await
}

async fn say(repo: &Repo, setup: Setup, script: Vec<Say>) -> Ran {
    let context = context().await;
    let session = session(&context).await;
    let mut registry = tools();
    #[cfg(unix)]
    registry.register(Arc::new(Later));
    registry.set_policy(Arc::new(BashCommandAllowlist {
        allowed_programs: vec!["git".to_string()],
    }));
    let model = Arc::new(Scripted::new(script));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let callback = setup.reply.map(|reply| -> ApprovalCallback {
        let (reply, asked) = (Mutex::new(reply), asked.clone());
        Arc::new(move |info| {
            let command = info.tool_input["command"].as_str().unwrap_or_default();
            asked
                .lock()
                .unwrap()
                .push((command.to_string(), info.warning.clone()));
            let answer = (reply.lock().unwrap())(&info);
            Box::pin(async move { Ok(answer) })
        })
    });
    let root = repo.path().to_path_buf();
    let git = GitService::new(context.pool(), setup.config.clone(), root);
    let git = Arc::new(git);
    let service = AgentService::new(model.clone(), context)
        .with_tool_registry(Arc::new(registry))
        .with_working_directory(repo.path().to_path_buf())
        .with_auto_mode(Some(Arc::new(Mutex::new(setup.mode))))
        .with_max_silent_rounds(None)
        .with_git_config(setup.config)
        .with_git(setup.checkpoints.then(|| git.clone()))
        .with_approval_callback(callback);
    let options = RequestOptions {
        authority: setup.authority,
        read_only: setup.read_only,
        background: setup.background,
        ..Default::default()
    };
    let response = service
        .send_with_options(session, "go".to_string(), None, options)
        .await
        .unwrap();
    let asked = asked.lock().unwrap().clone();
    Ran {
        asked,
        response,
        model,
        git,
    }
}

const DESTRUCTIVE: [&str; 4] = [
    "git reset --hard",
    "git clean -fd",
    "git stash drop",
    "cd . && git -C . checkout -- a.txt",
];

fn dirty() -> Repo {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    repo.write("a.txt", "stashed\n");
    repo.git(&["stash"]);
    repo.write("a.txt", "two\n");
    repo.write("new.txt", "new\n");
    repo
}

/// AT-1.
#[tokio::test]
async fn destructive_commands_ask_whatever_permits_the_call() {
    let plan = |repo: &Repo| {
        let root = repo.path();
        let mut plan = proposal(root, Uuid::new_v4(), vec![step("s", &[("a.txt", Modify)])])
            .plan()
            .clone();
        plan.architect = None;
        plan.approve();
        RunAuthority::Plan(Arc::new(EditScope::of_plan(&plan, "h", root).unwrap()))
    };
    for by_plan in [false, true] {
        let repo = dirty();
        let setup = Setup {
            authority: if by_plan {
                plan(&repo)
            } else {
                Default::default()
            },
            reply: Some(Box::new(|_| false)),
            ..Default::default()
        };
        let before = repo.visible_state();
        let ran = run(&repo, setup, &DESTRUCTIVE).await;
        let commands: Vec<&str> = ran.asked.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(commands, DESTRUCTIVE);
        assert!(ran.asked.iter().all(|(_, warning)| warning.is_some()));
        assert_eq!(repo.visible_state(), before);
        assert_eq!(repo.read("a.txt").as_deref(), Some("two\n"));
    }
}

/// AT-1: nobody to ask, and forced pushes.
#[tokio::test]
async fn destructive_commands_are_refused_when_nobody_can_answer() {
    for background in [false, true] {
        let repo = dirty();
        let setup = Setup {
            reply: background.then(|| -> Reply { Box::new(|_| true) }),
            background,
            ..Default::default()
        };
        let ran = run(&repo, setup, &DESTRUCTIVE).await;
        assert!(ran.asked.is_empty());
        assert!(ran.response.tool_log.iter().all(|r| r.denied));
        assert!(ran.model.seen().contains("Do not look for another way"));
        assert_eq!(repo.read("a.txt").as_deref(), Some("two\n"));
    }
    let push = "git push --force origin main";
    let repo = dirty();
    let ran = run(&repo, Setup::default(), &[push]).await;
    assert!(ran.asked.is_empty());
    assert!(ran.response.tool_log[0].denied);
    let mut setup = Setup::default();
    setup.config.safety.forced_push = crate::config::ForcedPush::Ask;
    let ran = run(&repo, setup, &[push]).await;
    assert_eq!(ran.asked.len(), 1);
    assert!(ran.asked[0].1.is_some());
}

/// AT-2. Since read-only requests have no shell (ADR 0014), not even
/// `git status` runs there; `git_inspect` reads instead.
#[tokio::test]
async fn plan_mode_only_reads() {
    let repo = dirty();
    repo.git(&["branch", "old"]);
    repo.git(&["tag", "v1"]);
    // Reading may refresh the index's timestamps, not what it says.
    let state = |repo: &Repo| {
        let (refs, _, status) = repo.visible_state();
        (refs, status)
    };
    let before = state(&repo);
    let setup = Setup {
        read_only: true,
        mode: PlanExecMode::Interactive,
        ..Default::default()
    };
    let ran = run(
        &repo,
        setup,
        &[
            "git status",
            "git branch -D old",
            "git tag -d v1",
            "git remote add x y",
            "git reflog expire --expire=now --all",
            "git diff --output=out.txt",
            "git status > out.txt",
        ],
    )
    .await;
    assert_eq!(ran.response.tool_log.len(), 7);
    assert!(ran.response.tool_log.iter().all(|r| !r.success));
    assert!(repo.read("out.txt").is_none());
    assert_eq!(state(&repo), before);
    assert!(!repo.git(&["remote"]).contains('x'));
}

/// AT-43, and reading without a prompt in every mode.
#[tokio::test]
async fn ordinary_git_runs_without_a_prompt() {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    repo.git(&["branch", "dev"]);
    repo.write("a.txt", "two\n");
    let commands = [
        "git status",
        "git switch dev",
        "git add a.txt",
        "git commit -m x",
    ];
    let ran = run(&repo, Setup::default(), &commands).await;
    assert!(ran.asked.is_empty(), "{:?}", ran.asked);
    assert!(ran.response.tool_log.iter().all(|r| r.success));

    let setup = Setup {
        mode: PlanExecMode::Interactive,
        ..Default::default()
    };
    let ran = run(&repo, setup, &["git log --oneline", "git branch topic"]).await;
    // `allow_bash` does not vouch for a change of the repository.
    assert_eq!(ran.asked, [("git branch topic".to_string(), None)]);
}

/// AT-44, AT-45, AT-51.
#[tokio::test]
async fn what_is_not_recognised_asks() {
    let repo = Repo::new(&[("a.txt", "one\n"), ("both", "x\n")]);
    repo.git(&["branch", "both"]);
    repo.git(&["branch", "dev"]);
    repo.git(&["config", "alias.undo", "reset --hard"]);
    let deny = || Setup {
        reply: Some(Box::new(|_| false)),
        ..Default::default()
    };
    let asking = [
        "git checkout a.txt",
        "git checkout both",
        "git frobnicate",
        "git status --frobnicate",
        "git undo",
        "git -C . reset",
        "crustly git undo --yes",
        "rm -rf .git",
    ];
    let ran = run(&repo, deny(), &asking).await;
    let commands: Vec<&str> = ran.asked.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(commands, asking);
    let ran = run(&repo, deny(), &["git checkout dev"]).await;
    assert!(ran.asked.is_empty());
    assert!(ran.response.tool_log[0].success);
}

/// AT-46.
#[tokio::test]
async fn an_approval_covers_one_run_of_one_state() {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    repo.write("a.txt", "two\n");
    let reset = "git reset --hard";
    let ran = run(&repo, Setup::default(), &[reset, "git status", reset]).await;
    assert_eq!(ran.asked.len(), 2);
    assert!(ran.asked[0].1.as_ref().unwrap().contains("a.txt"));
    assert_eq!(repo.read("a.txt").as_deref(), Some("one\n"));

    // HEAD moves while the user decides.
    repo.write("a.txt", "two\n");
    let path = repo.path().to_path_buf();
    let mut first = true;
    let setup = Setup {
        reply: Some(Box::new(move |_| {
            if std::mem::take(&mut first) {
                let done = std::process::Command::new("git")
                    .args(["commit", "--allow-empty", "-qm", "moved"])
                    .current_dir(&path)
                    .status()
                    .unwrap();
                assert!(done.success());
                return true;
            }
            false
        })),
        ..Default::default()
    };
    let ran = run(&repo, setup, &[reset]).await;
    assert_eq!(ran.asked.len(), 2);
    assert!(ran.asked[1].1.as_ref().unwrap().contains("changed while"));
    assert!(ran.response.tool_log[0].denied);
    assert_eq!(repo.read("a.txt").as_deref(), Some("two\n"));
}

/// AT-9, and one checkpoint for all the calls of a request.
#[tokio::test]
async fn only_a_request_that_changes_something_takes_a_checkpoint() {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    let setup = || Setup {
        checkpoints: true,
        ..Default::default()
    };
    let reads = vec![read("a.txt"), bash("git status"), bash("ls -la")];
    let ran = say(&repo, setup(), reads).await;
    assert!(ran.git.checkpoints().await.unwrap().is_empty());
    assert!(!repo.path().join(".git/refs/crustly").exists());

    let writes = vec![
        read("a.txt"),
        write("a.txt", "two\n"),
        bash("echo three > b.txt"),
    ];
    let ran = say(&repo, setup(), writes).await;
    let checkpoints = ran.git.checkpoints().await.unwrap();
    assert_eq!(checkpoints.len(), 1);
    assert_eq!(checkpoints[0].files, 2);
    assert_eq!(checkpoints[0].checkpoint.label, "go");
}

/// Another repository's commits cannot be pinned here, and need not be.
#[cfg(unix)]
#[tokio::test]
async fn a_loss_in_another_repository_does_not_stop_the_recording() {
    let repo = Repo::new(&[("a.txt", "one\n"), (".gitignore", "dep\n")]);
    let make =
        "git init -q dep && cd dep && git config user.name T && git config user.email t@e.com \
                && git commit -qm 1 --allow-empty && git commit -qm 2 --allow-empty";
    let made = std::process::Command::new("sh")
        .args(["-c", make])
        .current_dir(repo.path())
        .status();
    assert!(made.unwrap().success());
    let setup = Setup {
        checkpoints: true,
        ..Default::default()
    };
    let script = vec![
        bash("cd dep && git reset --hard HEAD~1"),
        write("b.txt", "1\n"),
    ];
    let ran = say(&repo, setup, script).await;
    assert_eq!(ran.asked.len(), 1, "{:?}", ran.asked);
    assert_eq!(ran.git.checkpoints().await.unwrap()[0].files, 1);
}

/// Stands for `powershell` with `run_in_background`.
#[cfg(unix)]
struct Later;

#[cfg(unix)]
#[async_trait::async_trait]
impl crate::llm::tools::Tool for Later {
    fn name(&self) -> &str {
        "powershell"
    }
    fn description(&self) -> &str {
        "Runs a command"
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({ "type": "object", "properties": { "command": { "type": "string" } } })
    }
    fn capabilities(&self) -> Vec<crate::llm::tools::ToolCapability> {
        vec![crate::llm::tools::ToolCapability::ExecuteShell]
    }
    async fn execute(
        &self,
        input: serde_json::Value,
        context: &crate::llm::tools::ToolExecutionContext,
    ) -> crate::llm::tools::error::Result<crate::llm::tools::ToolResult> {
        let child = std::process::Command::new("sh")
            .args(["-c", input["command"].as_str().unwrap()])
            .current_dir(&context.working_directory)
            .spawn()
            .unwrap();
        let id = crate::process::leave_running(child);
        Ok(
            crate::llm::tools::ToolResult::success("started".to_string())
                .with_metadata("background".to_string(), "true".to_string())
                .with_metadata("pid".to_string(), id.to_string()),
        )
    }
}

/// What a command in the background writes is recorded, and nothing is
/// undone or committed meanwhile.
#[cfg(unix)]
#[tokio::test]
async fn a_command_in_the_background_is_followed() {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    let setup = Setup {
        checkpoints: true,
        ..Default::default()
    };
    // It ends when the test says so.
    let command = "while ! test -e .git/go; do sleep 0.02; done; echo two > a.txt";
    let script = vec![Say::Call(
        "powershell",
        serde_json::json!({ "command": command }),
    )];
    let ran = say(&repo, setup, script).await;
    let shown = &ran.response.content;
    assert!(shown.contains("in the background"), "{shown}");
    assert!(ran.git.lock_alone().await.unwrap().is_none());
    repo.write(".git/go", "");
    let mut free = None;
    for _ in 0..200 {
        free = ran.git.lock_alone().await.unwrap();
        if free.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(free.is_some());
    assert_eq!(ran.git.checkpoints().await.unwrap()[0].files, 1);
}

/// AT-11.
#[cfg(unix)]
#[tokio::test]
async fn a_failed_checkpoint_asks_or_refuses() {
    for reply in [None, Some(false), Some(true)] {
        let repo = Repo::new(&[("a.txt", "one\n")]);
        // A file where the refs should go.
        repo.write(".git/refs/crustly", "");
        let setup = Setup {
            checkpoints: true,
            reply: reply.map(|answer| -> Reply { Box::new(move |_| answer) }),
            ..Default::default()
        };
        let script = vec![write("b.txt", "1\n"), write("c.txt", "1\n")];
        let ran = say(&repo, setup, script).await;
        let written = reply == Some(true);
        assert_eq!(repo.read("b.txt").is_some(), written);
        assert_eq!(repo.read("c.txt").is_some(), written);
        // Once accepted, it is for the whole task.
        let prompts = match reply {
            None => 0,
            Some(false) => 2,
            Some(true) => 1,
        };
        assert_eq!(ran.asked.len(), prompts);
        assert!(ran
            .asked
            .iter()
            .all(|(_, w)| w.as_ref().unwrap().contains("no way back")));
    }
}

/// AT-47.
#[tokio::test]
async fn a_deleted_branch_can_be_recovered() {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    repo.git(&["switch", "-qc", "topic"]);
    for n in ["1", "2", "3"] {
        repo.git(&["commit", "-qm", n, "--allow-empty"]);
    }
    let tip = repo.head();
    repo.git(&["switch", "-q", "main"]);
    let setup = Setup {
        checkpoints: true,
        ..Default::default()
    };
    let ran = run(&repo, setup, &["git branch -D topic"]).await;
    let warning = ran.asked[0].1.as_ref().unwrap();
    assert!(warning.contains("3 commit(s)"), "{warning}");
    assert!(warning.contains("A checkpoint is taken first"), "{warning}");
    assert!(!repo.git(&["branch"]).contains("topic"));
    repo.git(&["reflog", "expire", "--expire=now", "--all"]);
    repo.git(&["gc", "-q", "--prune=now"]);
    repo.git(&["branch", "topic", &tip]);
}

/// GIT-67: the checkpoint taken before a permitted loss brings files back.
#[tokio::test]
async fn an_approved_reset_leaves_the_users_work_recorded() {
    let repo = Repo::new(&[("a.txt", "one\n")]);
    repo.write("a.txt", "mine\n");
    let setup = Setup {
        checkpoints: true,
        ..Default::default()
    };
    let ran = run(&repo, setup, &["git reset --hard"]).await;
    assert_eq!(repo.read("a.txt").unwrap(), "one\n");
    let id = ran.git.checkpoints().await.unwrap()[0].checkpoint.id;
    let kept = repo.git(&["show", &format!("refs/crustly/{id}/before:a.txt")]);
    assert_eq!(kept, "mine");
}

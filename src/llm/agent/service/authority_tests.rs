//! What each request may do without asking, with the real file and shell
//! tools (docs/architect-editor.md §12).

use super::*;
use crate::llm::agent::authorization::EditScope;
use crate::llm::agent::test_support::*;
use crate::llm::tools::sandbox::{BashCommandAllowlist, DenyPathPrefixRule, DenyToolRule};
use crate::plan::FileOperation::{self, Create, Delete, Modify};
use serde_json::json;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a.txt", "b.txt"] {
        std::fs::write(dir.path().join(name), "one\n").unwrap();
    }
    dir
}

fn proposal_of(root: &Path, files: &[(&str, FileOperation)]) -> RunAuthority {
    let approved = approved(root, Uuid::new_v4(), vec![step("s", files)]);
    RunAuthority::Proposal(Arc::new(EditScope::of_proposal(&approved, root)))
}

fn plan_of(root: &Path, files: &[(&str, FileOperation)]) -> RunAuthority {
    let mut plan = proposal(root, Uuid::new_v4(), vec![step("s", files)])
        .plan()
        .clone();
    plan.architect = None;
    plan.approve();
    RunAuthority::Plan(Arc::new(EditScope::of_plan(&plan, "h", root).unwrap()))
}

struct Run {
    asked: Vec<String>,
    response: AgentResponse,
    model: Arc<Scripted>,
}

/// Run `script` on `authority` in `mode`, with a user who answers `answer`
/// to every prompt, or with nobody to ask.
async fn run(
    root: &Path,
    authority: RunAuthority,
    mode: PlanExecMode,
    answer: Option<bool>,
    script: Vec<Say>,
    setup: impl FnOnce(&mut ToolRegistry),
) -> Run {
    let context = context().await;
    let session = session(&context).await;
    let mut registry = tools();
    setup(&mut registry);
    let model = Arc::new(Scripted::new(script));
    let (callback, asked) = user(answer.unwrap_or_default());
    let service = AgentService::new(model.clone(), context)
        .with_tool_registry(Arc::new(registry))
        .with_working_directory(root.to_path_buf())
        .with_auto_mode(Some(Arc::new(std::sync::Mutex::new(mode))))
        .with_approval_callback(answer.map(|_| callback));
    let options = RequestOptions {
        authority,
        ..Default::default()
    };
    let response = service
        .send_with_options(session, "go".to_string(), None, options)
        .await
        .unwrap();
    let asked = asked.lock().unwrap().clone();
    Run {
        asked,
        response,
        model,
    }
}

fn text(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join(name)).unwrap_or_default()
}

/// AT-09.
#[tokio::test]
async fn a_proposal_authorizes_its_edits_in_every_mode() {
    for mode in [
        PlanExecMode::Interactive,
        PlanExecMode::AutoPlan,
        PlanExecMode::FullAuto,
    ] {
        for answer in [Some(true), None] {
            let dir = project();
            let root = dir.path();
            let result = run(
                root,
                proposal_of(root, &[("a.txt", Modify), ("new.txt", Create)]),
                mode.clone(),
                answer,
                vec![
                    read("a.txt"),
                    write("a.txt", "two\n"),
                    write("new.txt", "new\n"),
                    read("b.txt"),
                    write("b.txt", "two\n"),
                ],
                |_| {},
            )
            .await;
            assert_eq!(text(root, "a.txt"), "two\n");
            assert_eq!(text(root, "new.txt"), "new\n");
            if answer.is_some() {
                assert_eq!(result.asked, ["write_file: b.txt"], "{mode:?}");
                assert_eq!(text(root, "b.txt"), "two\n");
            } else {
                assert_eq!(text(root, "b.txt"), "one\n", "{mode:?}");
                assert!(result.model.seen().contains("nobody can be asked"));
                assert!(result.response.tool_log.last().unwrap().denied);
            }
        }
    }
}

/// AT-27: the answer covers one call.
#[tokio::test]
async fn allowing_an_edit_once_does_not_widen_the_scope() {
    let dir = project();
    let root = dir.path();
    let result = run(
        root,
        proposal_of(root, &[("a.txt", Modify)]),
        PlanExecMode::FullAuto,
        Some(true),
        vec![
            read("b.txt"),
            write("b.txt", "two\n"),
            read("b.txt"),
            write("b.txt", "three\n"),
        ],
        |_| {},
    )
    .await;
    assert_eq!(result.asked, ["write_file: b.txt", "write_file: b.txt"]);
}

/// AT-26, and shell commands in FullAuto.
#[tokio::test]
async fn destructive_operations_ask_even_when_planned_or_trusted() {
    let dir = project();
    let root = dir.path();
    let result = run(
        root,
        proposal_of(root, &[("a.txt", Modify), ("b.txt", Delete)]),
        PlanExecMode::FullAuto,
        Some(false),
        vec![
            bash("git clean -fd"),
            bash("git --version"),
            bash("rm b.txt"),
            read("a.txt"),
            write("a.txt", ""),
        ],
        |registry| {
            registry.set_policy(Arc::new(BashCommandAllowlist {
                allowed_programs: vec!["git".to_string()],
            }));
        },
    )
    .await;
    assert_eq!(
        result.asked,
        ["bash: git clean -fd", "bash: rm b.txt", "write_file: a.txt"]
    );
    assert_eq!(text(root, "a.txt"), "one\n");
    assert!(root.join("b.txt").exists());
}

/// AT-11 and AT-32: the policy is not overridden by an approval, and nobody
/// is asked about what it denies.
#[tokio::test]
async fn the_policy_blocks_planned_edits() {
    for by_path in [true, false] {
        for proposal in [true, false] {
            let dir = project();
            let root = dir.path();
            let files = [("a.txt", Modify)];
            let authority = if proposal {
                proposal_of(root, &files)
            } else {
                plan_of(root, &files)
            };
            let result = run(
                root,
                authority,
                PlanExecMode::AutoPlan,
                Some(true),
                vec![write("./a.txt", "two\n")],
                |registry| {
                    if by_path {
                        registry.set_policy(Arc::new(DenyPathPrefixRule::new("a.txt")));
                    } else {
                        registry.set_policy(Arc::new(DenyToolRule::new("write_file")));
                    }
                },
            )
            .await;
            assert!(result.asked.is_empty());
            assert_eq!(text(root, "a.txt"), "one\n");
            assert!(result.response.tool_log[0].denied);
        }
    }
}

/// AT-29: Plan Mode in `auto_plan`.
#[tokio::test]
async fn an_automatic_plan_runs_the_edits_it_lists() {
    let script = || {
        vec![
            read("a.txt"),
            write("a.txt", "two\n"),
            read("b.txt"),
            write("b.txt", "two\n"),
            bash("touch c.txt"),
        ]
    };
    let dir = project();
    let root = dir.path();
    let result = run(
        root,
        plan_of(root, &[("a.txt", Modify)]),
        PlanExecMode::AutoPlan,
        Some(false),
        script(),
        |_| {},
    )
    .await;
    assert_eq!(result.asked, ["write_file: b.txt", "bash: touch c.txt"]);
    assert_eq!(text(root, "a.txt"), "two\n");

    // Without a file list, and in `interactive` (AT-35), everything asks;
    // so does chat (AT-30).
    let dir = project();
    let root = dir.path();
    let mut unlisted = proposal(root, Uuid::new_v4(), vec![step("s", &[("a.txt", Modify)])])
        .plan()
        .clone();
    unlisted.tasks[0].files.clear();
    unlisted.approve();
    let unlisted = EditScope::of_plan(&unlisted, "h", root).unwrap();
    for (authority, mode) in [
        (
            RunAuthority::Plan(Arc::new(unlisted)),
            PlanExecMode::AutoPlan,
        ),
        (
            plan_of(root, &[("a.txt", Modify)]),
            PlanExecMode::Interactive,
        ),
        (RunAuthority::Chat, PlanExecMode::AutoPlan),
        (RunAuthority::Chat, PlanExecMode::Interactive),
    ] {
        let result = run(root, authority, mode, Some(false), script(), |_| {}).await;
        assert_eq!(
            result.asked,
            [
                "write_file: a.txt",
                "write_file: b.txt",
                "bash: touch c.txt"
            ]
        );
        assert_eq!(text(root, "a.txt"), "one\n");
    }
}

/// AT-35: `allow_bash` keeps its meaning outside proposals.
#[tokio::test]
async fn trusted_commands_run_without_asking_in_plan_mode() {
    let dir = project();
    let root = dir.path();
    let result = run(
        root,
        plan_of(root, &[("a.txt", Modify)]),
        PlanExecMode::Interactive,
        Some(false),
        vec![bash("echo hi")],
        |registry| {
            registry.set_policy(Arc::new(BashCommandAllowlist {
                allowed_programs: vec!["echo".to_string()],
            }));
        },
    )
    .await;
    assert!(result.asked.is_empty());
    assert!(result.response.tool_log[0].success);
}

/// AT-36: the mode is read for every call.
#[tokio::test]
async fn leaving_auto_plan_during_a_plan_asks_from_the_next_edit() {
    let dir = project();
    let root = dir.path();
    let context = context().await;
    let session = session(&context).await;
    let mode = Arc::new(std::sync::Mutex::new(PlanExecMode::AutoPlan));
    let asked = Asked::default();
    let (log, switch) = (asked.clone(), mode.clone());
    // The user answers the prompt about a command, and switches meanwhile.
    let callback: ApprovalCallback = Arc::new(move |info: ToolApprovalInfo| {
        log.lock().unwrap().push(info.tool_name);
        *switch.lock().unwrap() = PlanExecMode::Interactive;
        Box::pin(async { Ok(true) })
    });
    let model = Arc::new(Scripted::new(vec![
        read("a.txt"),
        write("a.txt", "two\n"),
        bash("true"),
        read("a.txt"),
        write("a.txt", "three\n"),
    ]));
    AgentService::new(model, context)
        .with_tool_registry(Arc::new(tools()))
        .with_working_directory(root.to_path_buf())
        .with_auto_mode(Some(mode))
        .with_approval_callback(Some(callback))
        .send_with_options(
            session,
            "go".to_string(),
            None,
            RequestOptions {
                authority: plan_of(root, &[("a.txt", Modify)]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(*asked.lock().unwrap(), ["bash", "write_file"]);
}

/// AT-33: a sub-agent works on its parent's authority.
#[tokio::test]
async fn a_sub_agent_has_its_parents_authority() {
    let dir = project();
    let root = dir.path();
    let result = run(
        root,
        plan_of(root, &[("a.txt", Modify)]),
        PlanExecMode::AutoPlan,
        Some(false),
        vec![
            Say::Call(
                "agent",
                json!({ "operation": "create", "description": "edit", "prompt": "edit it",
                    "agent_type": "implementer" }),
            ),
            read("a.txt"),
            write("a.txt", "two\n"),
            read("b.txt"),
            write("b.txt", "two\n"),
        ],
        |registry| registry.register(Arc::new(crate::llm::tools::agent::AgentTool)),
    )
    .await;
    let seen = result.model.seen();
    assert_eq!(result.asked, ["write_file: b.txt"], "{seen}");
    assert_eq!(text(root, "a.txt"), "two\n");
}

/// A planned edit changes its file and leaves no other one next to it.
#[tokio::test]
async fn planned_edits_leave_no_backup_file() {
    let dir = project();
    let root = dir.path();
    run(
        root,
        proposal_of(root, &[("a.txt", Modify)]),
        PlanExecMode::Interactive,
        None,
        vec![
            read("a.txt"),
            Say::Call(
                "edit_file",
                json!({ "path": "a.txt", "operation": "replace", "old_text": "one",
                    "new_text": "two", "create_backup": true }),
            ),
        ],
        |_| {},
    )
    .await;
    assert_eq!(text(root, "a.txt"), "two\n");
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 2);
}

/// A tool can end the run: the model is not called again.
#[tokio::test]
async fn a_run_ends_after_the_round_that_ended_it() {
    let context = context().await;
    let session = session(&context).await;
    let model = Arc::new(Scripted::new(vec![bash("true"), Say::Text("more")]));
    let ended = Arc::new(AtomicBool::new(true));
    let response = AgentService::new(model.clone(), context)
        .with_tool_registry(Arc::new(tools()))
        .with_auto_approve_tools(true)
        .send_with_options(
            session,
            "go".to_string(),
            None,
            RequestOptions {
                ended: Some(ended),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(model.requests().len(), 1);
    assert_eq!(response.tool_log.len(), 1);
    assert!(response.stopped.is_none());
}

/// At the round limit the one tool the run exists for is offered once more,
/// and its call runs.
#[tokio::test]
async fn the_last_call_offers_one_tool_and_runs_it() {
    let context = context().await;
    let session = session(&context).await;
    let model = Arc::new(Scripted::new(vec![
        bash("echo 1"),
        bash("echo 2"),
        Say::Calls(vec![
            ("bash", json!({ "command": "echo last" })),
            ("write_file", json!({ "path": "x", "content": "x" })),
        ]),
    ]));
    let response = AgentService::new(model.clone(), context)
        .with_tool_registry(Arc::new(tools()))
        .with_auto_approve_tools(true)
        .with_max_tool_iterations(2)
        .send_with_options(
            session,
            "go".to_string(),
            None,
            RequestOptions {
                last_call: Some("bash".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let last = model.requests().pop().unwrap();
    let offered: Vec<_> = last.tools.unwrap().into_iter().map(|t| t.name).collect();
    assert_eq!(offered, ["bash"]);
    assert!(response.stopped.is_some());
    let ran: Vec<_> = response.tool_log.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(ran, ["bash", "bash", "bash"]);
}

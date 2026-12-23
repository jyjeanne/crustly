//! What a request reports while it runs (docs/tui-redesign.md §8.1): AT-31
//! on the agent's side.

use super::*;
use crate::llm::agent::test_support::*;
use crate::llm::tools::{agent::AgentTool, SubAgentStatus};
use serde_json::json;
use std::path::Path;

struct Run {
    events: Vec<AgentEvent>,
    result: Result<AgentResponse>,
}

impl Run {
    /// How each call ended, in the order they began. Checks that each one
    /// began once and ended once, after it began.
    fn calls(&self) -> Vec<(String, ToolOutcome)> {
        let started = self
            .events
            .iter()
            .enumerate()
            .filter_map(|(at, e)| match e {
                AgentEvent::ToolStarted { call_id, name, .. } => Some((at, call_id, name)),
                _ => None,
            });
        let calls: Vec<_> = started
            .map(|(began, id, name)| {
                let ends = self
                    .events
                    .iter()
                    .enumerate()
                    .filter_map(|(at, e)| match e {
                        AgentEvent::ToolFinished { call_id, outcome } if call_id == id => {
                            Some((at, outcome))
                        }
                        _ => None,
                    });
                let ends: Vec<_> = ends.collect();
                assert_eq!(ends.len(), 1, "{name}: {:?}", self.events);
                assert!(ends[0].0 > began);
                (name.clone(), ends[0].1.clone())
            })
            .collect();
        let finished = self.events.iter();
        let finished = finished.filter(|e| matches!(e, AgentEvent::ToolFinished { .. }));
        assert_eq!(finished.count(), calls.len(), "{:?}", self.events);
        calls
    }

    fn statuses(&self) -> Vec<(String, ToolStatus)> {
        let calls = self.calls().into_iter();
        calls
            .map(|(name, outcome)| (name, outcome.status))
            .collect()
    }

    fn files(&self) -> Vec<(String, u32, u32)> {
        let changes = self.events.iter().filter_map(|e| match e {
            AgentEvent::FilesChanged(changes) => Some(changes),
            _ => None,
        });
        let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
        changes
            .flatten()
            .map(|c| (name(&c.path), c.added, c.removed))
            .collect()
    }
}

/// Run `script` for a user who answers through `ask`.
async fn run(
    root: &Path,
    script: Vec<Say>,
    ask: Option<ApprovalCallback>,
    cancel: CancellationToken,
) -> Run {
    let context = context().await;
    let session = session(&context).await;
    let mut registry = tools();
    registry.register(Arc::new(AgentTool));
    let service = AgentService::new(Arc::new(Scripted::new(script)), context)
        .with_tool_registry(Arc::new(registry))
        .with_working_directory(root.to_path_buf())
        .with_approval_callback(ask);
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let options = RequestOptions {
        events: Some(sender),
        cancel,
        ..Default::default()
    };
    let result = service
        .send_with_options(session, "go".to_string(), None, options)
        .await;
    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    Run { events, result }
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    dir
}

#[tokio::test]
async fn at_31_every_call_begins_and_ends_once() {
    let dir = project();
    let script = vec![
        Say::Calls(vec![
            ("read_file", json!({"path": "a.txt"})),
            ("read_file", json!({"path": "missing.txt"})),
            // Refused before it runs.
            ("read_file", json!({})),
            ("no_such_tool", json!({})),
        ]),
        // The same call again: its result comes from the cache.
        read("a.txt"),
        write("a.txt", "one\n2\n3\n"),
        bash("printf 'l1\\nl2\\nl3\\nl4\\n'; exit 3"),
        Say::Text("All done"),
    ];
    let (user, _) = user(true);
    let run = run(dir.path(), script, Some(user), CancellationToken::new()).await;
    run.result.as_ref().unwrap();

    let calls = run.calls();
    assert_eq!(calls.len(), 7);
    let read = |outcome: &ToolOutcome| (outcome.status, outcome.summary.clone());
    let of = |name: &'static str| calls.iter().filter(move |(n, _)| n == name).map(|(_, o)| o);
    let reads: Vec<_> = of("read_file").map(read).collect();
    let good = (ToolStatus::Ok, Some("2 lines".to_string()));
    assert_eq!(reads.iter().filter(|r| **r == good).count(), 2);
    let failed = |r: &&(ToolStatus, _)| r.0 == ToolStatus::Failed;
    assert_eq!(reads.iter().filter(failed).count(), 2);
    assert_eq!(
        of("no_such_tool").next().unwrap().status,
        ToolStatus::Failed
    );
    assert_eq!(of("write_file").next().unwrap().diff, Some((2, 1)));
    let bash = of("bash").next().unwrap();
    assert_eq!(bash.status, ToolStatus::Failed);
    assert_eq!(bash.tail.len(), 3);
    assert!(bash.tail[2].contains("l4"), "{:?}", bash.tail);
    assert_eq!(run.files(), [("a.txt".to_string(), 2, 1)]);

    // The text comes after the tools, as it was written.
    let text = run
        .events
        .iter()
        .position(|e| *e == AgentEvent::Text("All done".into()));
    let is_end = |e: &AgentEvent| matches!(e, AgentEvent::ToolFinished { .. });
    assert!(text.unwrap() > run.events.iter().rposition(is_end).unwrap());
}

#[tokio::test]
async fn at_31_a_denied_call_ends_as_denied() {
    let dir = project();
    let script = vec![bash("echo no > a.txt"), Say::Text("ok")];
    for ask in [Some(user(false).0), None] {
        let run = run(dir.path(), script.clone(), ask, CancellationToken::new()).await;
        assert_eq!(run.statuses(), [("bash".into(), ToolStatus::Denied)]);
        assert!(run.calls()[0].1.tail.is_empty());
    }
}

/// Cancelled at a prompt, or while a command runs: the calls after it end
/// too, and do not run.
#[tokio::test]
async fn at_31_cancelled_calls_end() {
    let late = || {
        vec![
            ("write_file", json!({"path": "late.txt", "content": "x"})),
            ("bash", json!({"command": "echo x > late.txt"})),
        ]
    };
    for first in ["true", "sleep 20"] {
        let dir = project();
        let mut calls = vec![("bash", json!({ "command": first }))];
        calls.extend(late());
        let cancel = CancellationToken::new();
        let stop = cancel.clone();
        let waits = first == "true";
        let ask: ApprovalCallback = Arc::new(move |_| {
            let stop = stop.clone();
            Box::pin(async move {
                if waits {
                    stop.cancel();
                    std::future::pending::<()>().await;
                }
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    stop.cancel();
                });
                Ok(true)
            })
        });
        let run = run(dir.path(), vec![Say::Calls(calls)], Some(ask), cancel).await;
        assert!(matches!(run.result, Err(AgentError::Cancelled)));
        let statuses = run.statuses();
        assert_eq!(statuses.len(), 3);
        for (name, status) in statuses {
            assert_eq!(status, ToolStatus::Cancelled, "{first}: {name}");
        }
        assert!(!dir.path().join("late.txt").exists(), "{first}");
    }
}

#[tokio::test]
async fn a_sub_agent_reports_its_states_and_files_only() {
    let dir = project();
    let task = json!({"description": "write it", "prompt": "Write new.txt"});
    let script = vec![
        Say::Call("agent", task),
        write("new.txt", "x\n"),
        Say::Text("child says"),
        Say::Text("parent says"),
    ];
    let (user, _) = user(true);
    let run = run(dir.path(), script, Some(user), CancellationToken::new()).await;
    run.result.as_ref().unwrap();
    let states: Vec<_> = run
        .events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::SubAgentChanged(report) => Some(report.status),
            _ => None,
        })
        .collect();
    use SubAgentStatus::{Completed, Queued, Running};
    assert_eq!(states, [Queued, Running, Completed]);
    assert_eq!(run.statuses(), [("agent".into(), ToolStatus::Ok)]);
    assert_eq!(run.files(), [("new.txt".to_string(), 1, 0)]);
    assert!(!run.events.contains(&AgentEvent::Text("child says".into())));
}

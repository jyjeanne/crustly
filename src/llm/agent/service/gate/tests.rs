//! Whole requests with a scripted model, the real tools and real checks
//! (docs/verification-engine.md §13).

use super::*;
use crate::config::VerificationConfig;
use crate::llm::agent::service::{AgentResponse, AgentService, RequestOptions};
use crate::llm::agent::test_support::{
    self, bash, read, script_check, trusting, write, Questions, Say, Scripted,
};
use crate::services::ServiceContext;
use std::time::Instant;
use uuid::Uuid;

// A file named in a script is part of its definition, and a change to it
// asks again: these scripts do not name `a.txt` in a way that is seen.
const NEEDS_GOOD: &str = "grep -q good [a].txt || { echo NOT GOOD; exit 1; }";

struct Fixture {
    dir: tempfile::TempDir,
    model: Arc<Scripted>,
    context: ServiceContext,
    session: Uuid,
    config: VerificationConfig,
    trust_all: bool,
    callback: Option<TrustCallback>,
    max_rounds: usize,
    policy: Option<crate::config::SecurityConfig>,
}

/// A project with `a.txt` and one check, trusted; corrections are on.
async fn fixture(check: &str, script: Vec<Say>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    script_check(dir.path(), check);
    let context = test_support::context().await;
    Fixture {
        dir,
        model: Arc::new(Scripted::new(script)),
        session: test_support::session(&context).await,
        context,
        config: VerificationConfig {
            auto_correct: true,
            ..Default::default()
        },
        trust_all: true,
        callback: None,
        max_rounds: 25,
        policy: None,
    }
}

impl Fixture {
    fn agent(&self) -> AgentService {
        let mut tools = test_support::tools();
        if let Some(policy) = &self.policy {
            tools.set_policy(policy.to_policy().into());
        }
        AgentService::new(self.model.clone(), self.context.clone())
            .with_tool_registry(Arc::new(tools))
            .with_working_directory(self.dir.path().to_path_buf())
            .with_auto_approve_tools(true)
            .with_max_tool_iterations(self.max_rounds)
            .with_verification(self.config.clone(), Vec::new())
            .with_check_trust(self.callback.clone(), self.trust_all)
    }

    async fn send(&self) -> AgentResponse {
        self.agent()
            .send_message_with_tools(self.session, "Make a.txt good".to_string(), None)
            .await
            .unwrap()
    }

    /// The report of one request.
    async fn report(&self) -> Report {
        *self.send().await.verification.unwrap()
    }

    fn ask(&mut self, answer: TrustAnswer) -> Questions {
        let (callback, asked) = trusting(answer);
        (self.callback, self.trust_all) = (Some(callback), false);
        asked
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
}

fn edit(content: &str) -> Vec<Say> {
    vec![read("a.txt"), write("a.txt", content), Say::Text("ok")]
}

/// AT-28, and AT-33: twelve calls are one correction.
#[tokio::test]
async fn a_failure_is_corrected_and_the_verdict_is_under_the_answer() {
    let mut script = edit("bad\n");
    let echo = |i| {
        (
            "bash",
            serde_json::json!({ "command": format!("echo {i}") }),
        )
    };
    script.push(Say::Calls((0..10).map(echo).collect()));
    script.extend(edit("good\n"));
    let f = fixture(NEEDS_GOOD, script).await;
    let response = f.send().await;
    let report = response.verification.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{report}");
    assert_eq!((report.corrections, report.runs), (1, 2));
    assert_eq!(report.changed, ["a.txt"]);
    assert!(
        response.content.contains("Verified"),
        "{}",
        response.content
    );
    let seen = f.model.seen();
    assert!(seen.contains("NOT GOOD") && seen.contains("check_output"));
}

/// AT-39, and V16: without `auto_correct` the model is not asked again.
#[tokio::test]
async fn the_verdict_does_not_come_from_the_model() {
    let mut f = fixture("exit 1", vec![]).await;
    f.config.auto_correct = false;
    f.model.say(vec![
        read("a.txt"),
        write("a.txt", "x\n"),
        Say::Text("All tests pass. Verified."),
    ]);
    let response = f.send().await;
    assert_eq!(f.model.requests().len(), 3);
    assert!(
        response.content.contains("check failed"),
        "{}",
        response.content
    );
    let report = response.verification.unwrap();
    assert_eq!((report.verdict, report.corrections), (Verdict::Failed, 0));
    // Kept for the next session.
    let agent = f.agent();
    let status = agent.verifier().status().await;
    assert_eq!(status.report.as_ref(), Some(&*report));
    // AT-19.
    assert!(!status.stale);
    std::fs::write(f.path("a.txt"), "y\n").unwrap();
    assert!(agent.verifier().status().await.stale);
}

/// AT-29 to AT-32.
#[tokio::test]
async fn corrections_end() {
    let many = |contents: &[&str]| contents.iter().flat_map(|c| edit(c)).collect::<Vec<_>>();
    let shows = "cat [a].txt; exit 1";
    for (check, script, corrections, why) in [
        (
            shows,
            many(&["a\n", "b\n", "c\n", "d\n", "e\n"]),
            3,
            "3 corrections",
        ),
        ("exit 1", many(&["a\n", "b\n", "c\n"]), 2, "fixed nothing"),
        (shows, many(&["a\n"]), 1, "changed nothing"),
        (shows, many(&["a\n", "b\n", "a\n", "c\n"]), 2, ""),
    ] {
        let f = fixture(check, script).await;
        let report = f.report().await;
        assert_eq!(report.verdict, Verdict::Failed, "{report}");
        assert_eq!(report.corrections, corrections, "{report}");
        println!("{why}: {}", report.reason);
        assert!(report.reason.contains(why), "{why}: {}", report.reason);
    }
}

/// AT-6 and AT-7.
#[tokio::test]
async fn an_unknown_check_is_asked_about_once_and_again_when_it_changes() {
    let mut f = fixture("touch ra''n", edit("x\n")).await;
    let asked = f.ask(TrustAnswer::No);
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    assert!(!f.path("ran").exists());
    assert_eq!(asked.lock().unwrap().len(), 1);

    let asked = f.ask(TrustAnswer::Project);
    for (content, times) in [("y\n", 1), ("z\n", 1)] {
        f.model.say(edit(content));
        assert_eq!(f.report().await.verdict, Verdict::Verified);
        assert_eq!(asked.lock().unwrap().len(), times);
    }
    script_check(f.dir.path(), "true");
    f.model.say(edit("w\n"));
    f.report().await;
    assert_eq!(asked.lock().unwrap().len(), 2);
}

/// "Not now" holds for the session, "once" for the request.
#[tokio::test]
async fn how_long_an_answer_holds() {
    for (answer, questions) in [(TrustAnswer::No, 1), (TrustAnswer::Once, 2)] {
        let mut f = fixture("true", vec![]).await;
        let asked = f.ask(answer);
        let agent = f.agent();
        for content in ["x\n", "y\n"] {
            f.model.say(edit(content));
            agent
                .send_message_with_tools(f.session, "go".to_string(), None)
                .await
                .unwrap();
        }
        assert_eq!(asked.lock().unwrap().len(), questions, "{answer:?}");
    }
}

/// AT-8 and AT-9: neither a policy nor a missing user is a success.
#[tokio::test]
async fn a_check_that_may_not_run_is_no_success() {
    let mut f = fixture("touch ra''n", edit("x\n")).await;
    f.policy = Some(crate::config::SecurityConfig {
        deny_tools: vec!["bash".to_string()],
        ..Default::default()
    });
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    assert_eq!(report.results[0].outcome, Outcome::Refused);

    f.policy = None;
    // `--auto-approve` is on.
    f.trust_all = false;
    f.model.say(edit("y\n"));
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    assert!(!f.path("ran").exists());
}

/// AT-35 and AT-45.
#[tokio::test]
async fn a_request_that_ends_at_a_limit_is_checked_once() {
    let mut f = fixture("echo ran >> .crustly/lo''g; exit 1", vec![]).await;
    f.max_rounds = 1;
    f.model.say(vec![bash("echo two > a.txt"), read("a.txt")]);
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Failed, "{report}");
    assert_eq!(report.changed, ["a.txt"]);
    let log = std::fs::read_to_string(f.path(".crustly/log")).unwrap();
    assert_eq!(log, "ran\n");
}

/// AT-36.
#[tokio::test]
async fn what_failed_before_is_not_corrected() {
    let mut f = fixture("echo broken; exit 1", edit("x\n")).await;
    f.config.baseline = BaselineMode::Eager;
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Failed, "{report}");
    assert_eq!(report.corrections, 0);
    assert!(report.reason.contains("no new failure"), "{report}");
}

/// AT-37 and AT-38.
#[tokio::test]
async fn a_weakened_test_is_flagged_only_in_a_correction() {
    let test = "#[test]\nfn t() { assert!(true); }\n";
    let ignored = "#[ignore]\n#[test]\nfn t() { assert!(true); }\n";
    let check = "grep -q ignore [t].rs || { echo FAILS; exit 1; }";
    let edit_test = |text: &str| vec![read("t.rs"), write("t.rs", text), Say::Text("ok")];

    let f = fixture(check, edit("x\n")).await;
    std::fs::write(f.path("t.rs"), test).unwrap();
    f.model.say(edit_test(ignored));
    let agent = f.agent();
    let response = agent
        .send_message_with_tools(f.session, "go".to_string(), None)
        .await
        .unwrap();
    let report = response.verification.unwrap();
    assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    assert!(!report.review_flags.is_empty());
    let accepted = agent.verifier().accept_flags().await.unwrap();
    assert_eq!(accepted.verdict, Verdict::Verified, "{accepted}");

    let f = fixture(check, edit_test(ignored)).await;
    std::fs::write(f.path("t.rs"), test).unwrap();
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Verified, "{report}");
    assert!(!report.notes.is_empty(), "listed: {report}");
}

/// AT-21.
#[tokio::test]
async fn a_request_stops_during_a_check() {
    let f = fixture("touch .crustly/started; exec sleep 60", edit("x\n")).await;
    let cancel = CancellationToken::new();
    let options = RequestOptions {
        cancel: cancel.clone(),
        ..Default::default()
    };
    let agent = f.agent();
    let stopped = Mutex::new(None);
    let stop = async {
        while !f.path(".crustly/started").exists() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        *lock(&stopped) = Some(Instant::now());
        cancel.cancel();
    };
    let request = agent.send_with_options(f.session, "go".to_string(), None, options);
    let (result, ()) = tokio::join!(request, stop);
    let since = lock(&stopped).unwrap().elapsed();
    // The model was done: its answer and what it changed are kept.
    let response = result.unwrap();
    assert!(response.content.starts_with("ok"), "{}", response.content);
    let report = response.verification.unwrap();
    assert!(report.cancelled);
    assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    assert_eq!(report.changed, ["a.txt"]);
    let messages = crate::services::MessageService::new(f.context.clone());
    let stored = messages.list_messages_for_session(f.session).await.unwrap();
    assert_eq!(stored.last().unwrap().content, "ok");
    assert!(since < Duration::from_secs(2), "{since:?}");
}

/// A request that changes nothing runs nothing, and says nothing.
#[tokio::test]
async fn reading_is_not_checked() {
    let f = fixture("touch ra''n", vec![read("a.txt"), Say::Text("It is one.")]).await;
    let response = f.send().await;
    assert_eq!(response.content, "It is one.");
    let verdict = response.verification.unwrap().verdict;
    assert_eq!(verdict, Verdict::NotRun);
    assert!(!f.path("ran").exists());
}

/// `/verify`, then `/verify fix`.
#[tokio::test]
async fn checks_on_demand() {
    let mut f = fixture(NEEDS_GOOD, vec![]).await;
    f.config.enabled = false;
    let agent = f.agent();
    let run = |correct| {
        let options = RequestOptions::default();
        agent.verify(Scope::All, None, correct, options)
    };
    let (report, answer) = run(None).await.unwrap();
    assert_eq!(report.verdict, Verdict::Failed, "{report}");
    assert!(answer.is_none() && f.model.requests().is_empty());

    f.model.say(edit("good\n"));
    let (report, answer) = run(Some(f.session)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{report}");
    assert_eq!(report.corrections, 1);
    assert!(answer.unwrap().content.contains("Verified"));
}

/// AT-44 and VER-58: the sub-agent reports, the parent's gate counts.
#[tokio::test]
async fn a_sub_agents_edits_are_the_parents() {
    let f = fixture(NEEDS_GOOD, vec![]).await;
    let task = serde_json::json!({ "description": "edit", "prompt": "Edit a.txt" });
    let mut script = vec![Say::Call("agent", task)];
    script.extend(edit("good\n"));
    script.push(Say::Text("The sub-agent did it."));
    f.model.say(script);
    let mut tools = test_support::tools();
    tools.register(Arc::new(crate::llm::tools::agent::AgentTool));
    let agent = f
        .agent()
        .with_tool_registry(Arc::new(tools))
        .with_subagents(
            1,
            crate::llm::agent::profiles::resolve_profiles(&Default::default()),
        );
    let response = agent
        .send_message_with_tools(f.session, "go".to_string(), None)
        .await
        .unwrap();
    let report = response.verification.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{report}");
    assert_eq!(report.changed, ["a.txt"]);
    assert!(f.model.seen().contains("Crustly's checks of its changes"));
}

/// AT-41, and the "out of scope" stop: a correction asks like any edit.
#[tokio::test]
async fn a_correction_has_no_more_rights_than_the_request() {
    let mut script = vec![bash("echo x > a.txt"), Say::Text("ok")];
    script.extend(edit("good\n"));
    let f = fixture(NEEDS_GOOD, script).await;
    let asked = test_support::Asked::default();
    let log = asked.clone();
    let agent = f
        .agent()
        .with_auto_approve_tools(false)
        .with_approval_callback(Some(Arc::new(move |info| {
            log.lock().unwrap().push(info.tool_name.clone());
            Box::pin(async move { Ok(info.tool_name == "bash") })
        })));
    let response = agent
        .send_message_with_tools(f.session, "go".to_string(), None)
        .await
        .unwrap();
    assert_eq!(*asked.lock().unwrap(), ["bash", "write_file"]);
    let report = response.verification.unwrap();
    assert_eq!(report.verdict, Verdict::Failed, "{report}");
    assert!(report.reason.contains("you refused"), "{report}");
}

/// VER-21: the report says why a command is not used.
#[tokio::test]
async fn a_command_that_needs_a_shell_is_named() {
    let mut f = fixture("true", edit("x\n")).await;
    f.config.command = Some("true && true".to_string());
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::NotRun);
    assert!(report.to_string().contains("needs a shell"), "{report}");
}

/// An optional formatter that wrote elsewhere: what it kept from running is
/// not known to be good.
#[tokio::test]
async fn an_optional_formatter_that_overruns_is_not_conclusive() {
    let mut f = fixture("true", edit("a  b\n")).await;
    std::fs::write(f.path("b.txt"), "mine\n").unwrap();
    let file = r#"version = 1
[[check]]
id = "format"
kind = "format"
run = ["sh", "-c", "! grep -l '  ' *.txt"]
fix = ["sh", "-c", "for f in *.txt; do echo x > $f; done"]
parser = "file-list"
required = false
[[check]]
id = "lint"
kind = "lint"
run = ["true"]
"#;
    std::fs::write(f.path(".crustly/verification.toml"), file).unwrap();
    f.config.auto_correct = false;
    let report = f.report().await;
    assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    assert!(report.reason.contains("b.txt"), "{report}");
    assert!(report.reason.contains("/verify restore"), "{report}");
}

/// A question that went away is asked again.
#[tokio::test]
async fn an_unanswered_question_is_no_refusal() {
    let mut f = fixture("true", vec![]).await;
    let asked = f.ask(TrustAnswer::Unanswered);
    let agent = f.agent();
    for _ in 0..2 {
        f.model.say(edit("x\n"));
        let response = agent
            .send_message_with_tools(f.session, "Edit".to_string(), None)
            .await
            .unwrap();
        let report = response.verification.unwrap();
        assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
    }
    assert_eq!(asked.lock().unwrap().len(), 2);
}

/// VER-51: a correction that leaves no check to run does not hide the failure.
#[tokio::test]
async fn a_correction_cannot_remove_the_checks() {
    for config in ["version = ", "version = 1\n"] {
        let mut script = edit("bad\n");
        script.extend([
            read(".crustly/verification.toml"),
            write(".crustly/verification.toml", config),
            Say::Text("Fixed."),
        ]);
        let f = fixture(NEEDS_GOOD, script).await;
        let report = f.report().await;
        assert_eq!(report.verdict, Verdict::Inconclusive, "{report}");
        assert_eq!(
            report.review_flags,
            ["check-config: .crustly/verification.toml"]
        );
        assert_eq!(report.corrections, 1);
    }
}

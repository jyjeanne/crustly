//! The part of commits that needs the agent: the model that writes the
//! message, and what is said after a task (docs/git-checkpoints.md §7.3,
//! §7.6).

use super::service::AgentService;
use crate::config::CommitMode;
use crate::git::message::{Message as CommitMessage, Style};
use crate::git::plan::{CommitPlan, CommitResult, Verdict};
use crate::git::GitService;
use crate::llm::provider::router::ModelTier;
use crate::llm::provider::{extract_think_tags, ContentBlock, LLMRequest, Message};
use crate::verification::{Report, Verdict as Checked};
use anyhow::{bail, Context, Result};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

/// Room for the answer, with what some models think first.
const ANSWER_TOKENS: u32 = 2_048;
const TIME_LIMIT: Duration = Duration::from_secs(180);

/// What a request changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskChanges {
    pub checkpoint: Uuid,
    pub files: usize,
}

impl From<&Report> for Verdict {
    fn from(report: &Report) -> Self {
        let why = report.reason.clone();
        match report.verdict {
            Checked::Verified => Self::Verified(why),
            Checked::Failed => Self::Failed,
            Checked::Partial | Checked::Inconclusive => Self::Open(why),
            Checked::NotRun => Self::NotRun,
        }
    }
}

impl AgentService {
    /// What the project's checks said about the files as they are now.
    pub async fn verdict(&self) -> Verdict {
        let report = self.verifier().current_report().await;
        report.as_ref().map(Verdict::from).unwrap_or_default()
    }

    /// The message for `plan`, by a model of the session's provider, or one
    /// made without it and why (GIT-44, GIT-49).
    pub async fn commit_message(&self, plan: &CommitPlan) -> (CommitMessage, Option<String>) {
        // The other tiers may be on another provider; the diff stays here.
        let model = match self.model_router() {
            Some(router) => router.resolve(ModelTier::Fast).1.to_string(),
            None => self.provider_model().to_string(),
        };
        let style = self.git().map(|git| {
            let config = &git.config().commit;
            Style {
                body: config.include_body,
                extra_types: config.extra_types.clone(),
            }
        });
        let window = self.provider().context_window(&model).unwrap_or(8_192);
        plan.propose_message(&style.unwrap_or_default(), window, |system, text| {
            self.plain_answer(plan.session, &model, system, text)
        })
        .await
    }

    /// One call without tools or history.
    async fn plain_answer(
        &self,
        session: Uuid,
        model: &str,
        system: String,
        text: String,
    ) -> Result<String> {
        let request = LLMRequest::new(model, vec![Message::user(text)])
            .with_system(system)
            .with_max_tokens(ANSWER_TOKENS);
        let response = tokio::time::timeout(TIME_LIMIT, self.provider().complete(request))
            .await
            .context("it took too long")??;
        let usage = &response.usage;
        let cost = self
            .provider()
            .calculate_cost(model, usage.input_tokens, usage.output_tokens);
        let tokens = usage.input_tokens.saturating_add(usage.output_tokens);
        let sessions = crate::services::SessionService::new(self.context().clone());
        let tokens = i32::try_from(tokens).unwrap_or(i32::MAX);
        if let Err(e) = sessions.update_session_usage(session, tokens, cost).await {
            tracing::warn!("The cost of a commit message was not recorded: {e:#}");
        }
        let answer: String = response
            .content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let (_, answer) = extract_think_tags(&answer);
        if answer.trim().is_empty() {
            bail!("it gave no answer");
        }
        Ok(answer)
    }

    /// After a task that changed files: commit when `[git.commit] mode` is
    /// `auto` and nothing speaks against it, else offer to. What to tell the
    /// user, if anything.
    pub async fn after_task(&self, session: Uuid, verdict: Verdict) -> Option<String> {
        let git = self.git()?;
        if git.config().commit.mode == CommitMode::Manual || !git.checkpoints_on() {
            return None;
        }
        match self.offer_or_commit(git, session, verdict).await {
            Ok(text) => text,
            Err(e) => {
                tracing::warn!("Could not look at what the task changed: {e:#}");
                None
            }
        }
    }

    async fn offer_or_commit(
        &self,
        git: &Arc<GitService>,
        session: Uuid,
        verdict: Verdict,
    ) -> Result<Option<String>> {
        let Some(plan) = git.commit_plan(session, None, verdict).await? else {
            return Ok(None);
        };
        let checks = match &plan.verdict {
            Verdict::NotRun => "",
            Verdict::Verified(_) => ", verified",
            Verdict::Open(_) => ", not fully verified",
            Verdict::Failed => ", checks failed. /git undo or",
        };
        let stop = if plan.verdict == Verdict::Failed {
            ""
        } else {
            "."
        };
        let count = plan.files.len();
        let offer = format!("{count} file(s) changed{checks}{stop} /git commit");
        if git.config().commit.mode != CommitMode::Auto {
            return Ok(Some(offer));
        }
        let not_now = |why: &str| Ok(Some(format!("{offer} (not automatic: {why})")));
        let checkpoints = git.checkpoints().await?;
        let started = checkpoints
            .into_iter()
            .find(|c| c.checkpoint.session_id == session && c.files > 0);
        let Some(started) = started.map(|c| c.checkpoint.head) else {
            return not_now("its checkpoint is gone");
        };
        // Before the diff is sent anywhere.
        let neutral = crate::git::message::fallback(&[]);
        if let Some(why) = plan.auto_refusal(&neutral, &started) {
            return not_now(&why);
        }
        let (message, _) = self.commit_message(&plan).await;
        if let Some(why) = plan.auto_refusal(&message, &started) {
            return not_now(&why);
        }
        Ok(Some(
            match git.commit(&plan, &message, &plan.hash(&message)).await? {
                CommitResult::Done(report) => report.to_string(),
                CommitResult::Changed(_) => return not_now("something changed meanwhile"),
                CommitResult::Refused(why) => return not_now(&why),
                CommitResult::Failed(output) => format!("The commit failed:\n{output}"),
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GitConfig;
    use crate::git::test_support::Repo;
    use crate::llm::agent::service::RequestOptions;
    use crate::llm::agent::test_support::{self, read, write, Say, Scripted};

    struct Bench {
        repo: Repo,
        model: Arc<Scripted>,
        service: AgentService,
        session: Uuid,
    }

    async fn bench(mode: CommitMode, script: Vec<Say>) -> Bench {
        let repo = Repo::new(&[("a.txt", "one\n")]);
        let context = test_support::context().await;
        let session = test_support::session(&context).await;
        let mut config = GitConfig::default();
        config.commit.mode = mode;
        let root = repo.path().to_path_buf();
        let git = Arc::new(GitService::new(context.pool(), config, root.clone()));
        let model = Arc::new(Scripted::new(script));
        let service = AgentService::new(model.clone(), context)
            .with_tool_registry(Arc::new(test_support::tools()))
            .with_working_directory(root)
            .with_auto_approve_tools(true)
            .with_git(Some(git));
        Bench {
            repo,
            model,
            service,
            session,
        }
    }

    fn edits(answer: &'static str) -> Vec<Say> {
        vec![
            read("a.txt"),
            write("a.txt", "two\n"),
            Say::Text("done"),
            Say::Text(answer),
        ]
    }

    impl Bench {
        async fn work(&self) -> Option<TaskChanges> {
            let (go, options) = ("go".to_string(), RequestOptions::default());
            let sent = self
                .service
                .send_with_options(self.session, go, None, options);
            sent.await.unwrap().task
        }
    }

    #[tokio::test]
    async fn an_offer_after_a_task_and_nothing_in_manual_mode() {
        for (mode, expected) in [
            (CommitMode::Offer, Some("1 file(s) changed. /git commit")),
            (CommitMode::Manual, None),
        ] {
            let bench = bench(mode, edits("feat: x")).await;
            assert_eq!(bench.work().await.unwrap().files, 1);
            let said = bench
                .service
                .after_task(bench.session, Verdict::NotRun)
                .await;
            assert_eq!(said.as_deref(), expected);
        }
    }

    /// AT-37, from the service: without a verdict nothing is committed, and
    /// no model is asked.
    #[tokio::test]
    async fn auto_commits_verified_work_only() {
        let bench = bench(CommitMode::Auto, edits("feat: write two")).await;
        bench.work().await;
        let (head, calls) = (bench.repo.head(), bench.model.requests().len());
        let said = bench
            .service
            .after_task(bench.session, Verdict::NotRun)
            .await;
        assert!(said.unwrap().contains("not automatic: checks: not run"));
        assert_eq!(bench.repo.head(), head);
        assert_eq!(bench.model.requests().len(), calls);

        let verified = Verdict::Verified("test".to_string());
        let said = bench.service.after_task(bench.session, verified).await;
        assert!(said.unwrap().contains("feat: write two"));
        assert_eq!(
            bench.repo.git(&["log", "-1", "--format=%s"]),
            "feat: write two"
        );
        let request = bench.model.requests().pop().unwrap();
        assert!(request.tools.unwrap_or_default().is_empty());
        assert_eq!(request.messages.len(), 1);
    }

    /// GIT-59 with real checks: a formatter rewrites what the model wrote,
    /// and the whole is verified, committed, or taken back.
    #[cfg(unix)]
    #[tokio::test]
    async fn checked_and_formatted_work_is_committed_or_undone() {
        let checks = r#"version = 1
[[check]]
id = "format"
kind = "format"
run = ["sh", "-c", "! grep -l '  ' *.txt"]
fix = ["sh", "-c", "for f in *.txt; do t=$(tr -s ' ' < $f); echo \"$t\" > $f; done"]
parser = "file-list"
[[check]]
id = "lint"
kind = "lint"
run = ["true"]
"#;
        for commits in [true, false] {
            let mut bench = bench(CommitMode::Auto, Vec::new()).await;
            bench.repo.write(".crustly/verification.toml", checks);
            bench.repo.git(&["add", "-A"]);
            bench.repo.git(&["commit", "-qm", "checks"]);
            bench.service = bench
                .service
                .with_verification(Default::default(), Vec::new())
                .with_check_trust(None, true);
            bench.model.say(vec![
                read("a.txt"),
                write("a.txt", "two  words\n"),
                Say::Text("done"),
                Say::Text("feat: write two words"),
            ]);
            assert_eq!(bench.work().await.unwrap().files, 1);
            let formatted = || bench.repo.read("a.txt").unwrap();
            assert_eq!(formatted(), "two words\n");
            let verdict = bench.service.verdict().await;
            assert_eq!(verdict, Verdict::Verified("format, lint".to_string()));

            if commits {
                let said = bench.service.after_task(bench.session, verdict).await;
                assert!(said.as_ref().unwrap().contains("Committed"), "{said:?}");
                assert_eq!(bench.repo.git(&["show", "HEAD:a.txt"]), "two words");
                continue;
            }
            // What was checked is not what is there.
            bench.repo.write("b.txt", "mine\n");
            assert_eq!(bench.service.verdict().await, Verdict::NotRun);
            let git = bench.service.git().unwrap();
            let preview = git.undo_preview(bench.session, None).await.unwrap();
            let preview = preview.unwrap();
            let all = preview.selected(false);
            git.undo(&preview, &all, false).await.unwrap();
            assert_eq!(formatted(), "one\n");
        }
    }
}

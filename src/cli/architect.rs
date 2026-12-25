//! `crustly architect` (docs/architect-editor.md §11): propose, show, apply.
//! Nobody can answer a prompt here: what would ask is refused.

use crate::config::{Config, PlanExecMode};
use crate::llm::agent::architect::{review_text, Control, Proposed, Workflow};
use crate::llm::agent::proposal::content_hash;
use crate::llm::agent::AgentService;
use crate::plan::{PlanDocument, PlanStatus};
use crate::services::{PlanService, ServiceContext, SessionService};
use anyhow::{Context, Result};
use clap::{Args, Subcommand, ValueEnum};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ArchitectArgs {
    /// The change to design. The architect only reads the project
    #[arg(required = true)]
    pub request: Option<String>,

    #[command(subcommand)]
    pub operation: Option<ArchitectCommands>,
}

#[derive(Subcommand, Debug)]
pub enum ArchitectCommands {
    /// Print a proposal
    Show {
        id: Uuid,
        #[arg(long, value_enum, default_value_t)]
        format: ShowFormat,
    },
    /// Approve a proposal and have the editor apply it, or continue one that
    /// failed or was interrupted. Edits outside the proposal and destructive
    /// operations are refused. Exits 3 when a check failed or could not run
    Apply {
        id: Uuid,
        /// Apply although files changed since the proposal
        #[arg(long)]
        allow_stale: bool,
        /// Also run shell commands that [security] allow_bash does not trust.
        /// Edits outside the proposal and destructive commands stay refused
        #[arg(long)]
        auto_approve: bool,
        /// Trust the project's checks for this run: they run the project's
        /// code with your rights
        #[arg(long)]
        trust_verification: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum ShowFormat {
    #[default]
    Text,
    Json,
}

/// Run the command and return its exit code.
pub(super) async fn run(config: &Config, args: ArchitectArgs) -> u8 {
    match execute(config, args).await {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:#}");
            1
        }
    }
}

async fn execute(config: &Config, args: ArchitectArgs) -> Result<u8> {
    let db = crate::db::Database::connect(&config.database.path).await?;
    db.run_migrations().await?;
    let context = ServiceContext::new(db.pool().clone());
    match args.operation {
        None => {
            let request = args.request.unwrap_or_default();
            anyhow::ensure!(!request.trim().is_empty(), "say what to design");
            let agent = agent(config, &db, context, false, false).await?;
            propose(&workflow(config, agent.clone()), &agent, &request).await
        }
        Some(ArchitectCommands::Show { id, format }) => {
            println!("{}", show(&context, id, format).await?);
            Ok(0)
        }
        Some(ArchitectCommands::Apply {
            id,
            allow_stale,
            auto_approve,
            trust_verification,
        }) => {
            // Before a model is loaded.
            let status = stored(&context, id).await?.status;
            let agent = agent(config, &db, context, auto_approve, trust_verification).await?;
            apply(&workflow(config, agent), id, status, allow_stale).await
        }
    }
}

fn workflow(config: &Config, agent: Arc<AgentService>) -> Workflow {
    Workflow::new(agent, &config.architect)
}

async fn agent(
    config: &Config,
    db: &crate::db::Database,
    context: ServiceContext,
    auto_approve: bool,
    trust_verification: bool,
) -> Result<Arc<AgentService>> {
    let provider = crate::llm::provider::create_provider(config)?;
    let memory = super::memory_store(db.pool(), config, &provider);
    let mut tools = super::build_tool_registry(config, memory.clone());
    super::connect_configured_mcp_servers(&mut tools, config).await;
    tools.set_policy(config.security.to_policy().into());
    let mode = if auto_approve {
        PlanExecMode::FullAuto
    } else {
        PlanExecMode::Interactive
    };
    // No callbacks: a call that needs approval is refused, and a check that
    // is not trusted is reported as such.
    let service = super::configure_agent(
        AgentService::new(provider, context)
            .with_memory(memory)
            .with_tool_registry(Arc::new(tools))
            .with_system_prompt(super::prompt_for_shell(super::SYSTEM_PROMPT, config))
            .with_working_directory(std::env::current_dir()?)
            .with_auto_mode(Some(Arc::new(Mutex::new(mode))))
            .with_check_trust(None, trust_verification)
            .with_verification_watcher(Arc::new(super::verify::Progress)),
        config,
    )?;
    Ok(Arc::new(service))
}

/// Progress goes to stderr; Ctrl+C stops at the next safe point, so that what
/// was done is recorded.
fn control() -> Control {
    let control = Control {
        progress: Arc::new(|line| eprintln!("{line}")),
        ..Default::default()
    };
    let cancel = control.cancel.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            eprintln!("Stopping…");
            cancel.cancel();
        }
    });
    control
}

async fn propose(workflow: &Workflow, agent: &AgentService, request: &str) -> Result<u8> {
    let session = SessionService::new(agent.context().clone())
        .create_session(Some("CLI architect".to_string()))
        .await?;
    match workflow.propose(session.id, request, &control()).await? {
        Proposed::Proposal(proposal) => {
            let id = proposal.plan().id;
            println!("{}\n", review_text(proposal.plan()));
            println!("Proposal: {id}\nHash:     {}\n", proposal.hash());
            println!("Nothing was edited. To apply it: crustly architect apply {id}");
            Ok(0)
        }
        Proposed::Answer(text) => {
            println!("{text}");
            eprintln!("The architect made no proposal.");
            Ok(1)
        }
    }
}

async fn stored(context: &ServiceContext, id: Uuid) -> Result<PlanDocument> {
    PlanService::new(context.clone())
        .find_by_id(id)
        .await?
        .filter(|plan| plan.architect.is_some())
        .with_context(|| format!("there is no proposal {id}"))
}

async fn show(context: &ServiceContext, id: Uuid, format: ShowFormat) -> Result<String> {
    let plan = stored(context, id).await?;
    Ok(match format {
        ShowFormat::Text => format!("{}\n\nHash: {}", review_text(&plan), content_hash(&plan)),
        ShowFormat::Json => serde_json::to_string_pretty(&plan)?,
    })
}

/// The command is the user's approval of the stored proposal.
async fn apply(workflow: &Workflow, id: Uuid, status: PlanStatus, allow_stale: bool) -> Result<u8> {
    let approval = if status == PlanStatus::PendingApproval {
        workflow.approve_stored(id, allow_stale).await
    } else {
        workflow.resume(id, allow_stale).await
    };
    let approval = approval.map_err(|e| {
        let stale = matches!(e, crate::llm::agent::architect::WorkflowError::Stale(_));
        let e = anyhow::Error::from(e);
        match stale {
            true => e.context("not applied (--allow-stale applies it to the files as they are)"),
            false => e,
        }
    })?;
    eprintln!("Applying {id}\nHash: {}", approval.hash());
    let report = workflow.apply(approval, &control()).await?;
    println!("{report}");
    Ok(u8::try_from(report.exit_code()).unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::agent::profiles::resolve_profiles;
    use crate::llm::agent::test_support::{self, draft, read, step, write, Say, Scripted};
    use crate::plan::FileOperation::Modify;

    /// AT-24.
    #[tokio::test]
    async fn propose_show_and_apply_headless() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.txt", "b.txt"] {
            std::fs::write(dir.path().join(name), "one\n").unwrap();
        }
        let text = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        let context = test_support::context().await;
        let proposal = draft(vec![step("edit a", &[("a.txt", Modify)])]);
        let proposal = Say::Call("submit_proposal", serde_json::to_value(proposal).unwrap());
        let model = Arc::new(Scripted::new(vec![proposal.clone()]));
        let agent = |mode, check: &str, trusted| {
            Arc::new(
                AgentService::new(model.clone(), context.clone())
                    .with_tool_registry(Arc::new(test_support::tools()))
                    .with_working_directory(dir.path().to_path_buf())
                    .with_auto_mode(Some(Arc::new(Mutex::new(mode))))
                    .with_verification(
                        crate::config::VerificationConfig {
                            command: Some(check.to_string()),
                            ..Default::default()
                        },
                        Vec::new(),
                    )
                    .with_check_trust(None, trusted)
                    .with_subagents(1, resolve_profiles(&Default::default())),
            )
        };
        let config = Config::default();
        let newest = || async {
            let sql = "SELECT id FROM plans ORDER BY rowid DESC LIMIT 1";
            let id: String = sqlx::query_scalar(sql)
                .fetch_one(&context.pool())
                .await
                .unwrap();
            Uuid::parse_str(&id).unwrap()
        };
        let pending = PlanStatus::PendingApproval;

        // Proposing edits nothing; a check that may not run is no success.
        let asking = agent(PlanExecMode::Interactive, "true", false);
        let w = workflow(&config, asking.clone());
        assert_eq!(propose(&w, &asking, "Change a").await.unwrap(), 0);
        assert_eq!(text("a.txt"), "one\n");
        let first = newest().await;
        let shown = show(&context, first, ShowFormat::Text).await.unwrap();
        assert!(
            shown.contains("a.txt") && shown.contains("Hash: "),
            "{shown}"
        );
        let shown = show(&context, first, ShowFormat::Json).await.unwrap();
        let shown: PlanDocument = serde_json::from_str(&shown).unwrap();
        assert_eq!(shown.id, first);
        model.say(vec![
            read("a.txt"),
            write("a.txt", "two\n"),
            read("b.txt"),
            write("b.txt", "two\n"),
            Say::Text("ok"),
        ]);
        let code = apply(&w, first, pending.clone(), false).await.unwrap();
        assert_eq!((code, text("a.txt").as_str()), (3, "two\n"));
        assert_eq!(text("b.txt"), "one\n");
        assert!(apply(&w, first, pending.clone(), false).await.is_err());

        // --auto-approve trusts no check; edits outside stay refused.
        // Neither `true` nor `false` is a program on Windows.
        let (passes, fails) = match cfg!(windows) {
            true => ("cargo --version", "cargo --no-such-flag"),
            false => ("true", "false"),
        };
        for (check, trusted, expected) in [(passes, true, 0), (fails, true, 3), (passes, false, 3)]
        {
            let auto = agent(PlanExecMode::FullAuto, check, trusted);
            let w = Workflow::new(
                auto.clone(),
                &crate::config::ArchitectConfig { max_fix_rounds: 0 },
            );
            model.script.lock().unwrap().clear();
            model.say(vec![proposal.clone()]);
            assert_eq!(propose(&w, &auto, "Change a").await.unwrap(), 0);
            let id = newest().await;
            model.say(vec![
                read("a.txt"),
                write("a.txt", &format!("{check}{trusted}\n")),
                read("b.txt"),
                write("b.txt", "two\n"),
                Say::Text("ok"),
            ]);
            let code = apply(&w, id, pending.clone(), false).await.unwrap();
            assert_eq!(code, expected);
            assert_eq!(text("b.txt"), "one\n");
        }

        // Stale: refused, then allowed. A step that fails exits 1.
        model.script.lock().unwrap().clear();
        model.say(vec![proposal]);
        propose(&w, &asking, "Change a").await.unwrap();
        let id = newest().await;
        std::fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
        let error = apply(&w, id, pending.clone(), false).await.unwrap_err();
        assert!(format!("{error:#}").contains("a.txt"), "{error:#}");
        model.say(vec![Say::Text("nothing done")]);
        assert_eq!(apply(&w, id, pending, true).await.unwrap(), 1);
        assert_eq!(text("a.txt"), "changed\n");
    }
}

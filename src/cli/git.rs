//! `crustly git` (docs/git-checkpoints.md §11). Nobody is asked anything
//! here: what changes the project needs `--yes`.

use crate::config::Config;
use crate::git::message::Message;
use crate::git::plan::{CommitResult, Verdict};
use crate::git::report::find_checkpoint;
use crate::git::undo::UndoPreview;
use crate::git::GitService;
use crate::llm::agent::AgentService;
use crate::services::ServiceContext;
use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use std::sync::Arc;
use uuid::Uuid;

const DONE: u8 = 0;
const ERROR: u8 = 1;
const REFUSED: u8 = 2;
const NOTHING: u8 = 3;

#[derive(Args, Debug)]
pub struct GitArgs {
    #[command(subcommand)]
    pub operation: GitCommands,

    /// The session whose changes are meant [default: the one that changed
    /// files here last]
    #[arg(long, global = true)]
    pub session: Option<Uuid>,
}

#[derive(Subcommand, Debug)]
pub enum GitCommands {
    /// Branch, Crustly's uncommitted changes, yours, and the last checkpoint
    Status {
        #[arg(long)]
        json: bool,
    },
    /// The diff of Crustly's changes only
    Diff,
    /// List the checkpoints of this working tree
    Checkpoints {
        #[arg(long)]
        json: bool,
    },
    /// Take back what the last task changed, or everything since a checkpoint
    Undo {
        /// The start of a checkpoint's id
        id: Option<String>,
        /// Do it; without this, only what would be done is shown
        #[arg(long)]
        yes: bool,
        /// Restore the other files although some cannot be
        #[arg(long)]
        partial: bool,
        /// Also take back what was changed while a command ran
        #[arg(long)]
        observed: bool,
    },
    /// Commit Crustly's changes
    Commit {
        /// Do it; without this, only what would be committed is shown
        #[arg(long, conflicts_with = "preview")]
        yes: bool,
        /// Show the message and the files, and commit nothing
        #[arg(long)]
        preview: bool,
        /// The message, instead of one written by the model
        #[arg(short, long)]
        message: Option<String>,
        #[arg(long, requires = "preview")]
        json: bool,
    },
}

/// Run the command and return its exit code.
pub(super) async fn run(config: &Config, args: GitArgs) -> u8 {
    match execute(config, args).await {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:#}");
            ERROR
        }
    }
}

async fn execute(config: &Config, args: GitArgs) -> Result<u8> {
    let db = crate::db::Database::connect(&config.database.path).await?;
    db.run_migrations().await?;
    let context = ServiceContext::new(db.pool().clone());
    let root = std::env::current_dir()?;
    crate::git::repo::Repo::open(&root).map_err(anyhow::Error::msg)?;
    let git = GitService::new(context.pool(), config.git.clone(), root);
    let git = Arc::new(git);
    for report in git.startup().await? {
        eprintln!("{report}");
    }
    let session = match args.session {
        Some(session) => Some(session),
        None => git.last_session().await?,
    };
    let nothing = |what: &str| {
        println!("{what}");
        Ok(NOTHING)
    };
    match args.operation {
        GitCommands::Status { json } => {
            let status = git.status(session).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!("{status}");
            }
            Ok(DONE)
        }
        GitCommands::Checkpoints { json } => {
            let all = git.checkpoints().await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&all)?);
            } else if all.is_empty() {
                return nothing("No checkpoint in this working tree.");
            }
            for checkpoint in all.iter().filter(|_| !json) {
                println!("{}", checkpoint.line());
            }
            Ok(DONE)
        }
        GitCommands::Diff => {
            let diff = match session {
                Some(session) => git.diff(session).await?,
                None => String::new(),
            };
            if diff.is_empty() {
                return nothing("Crustly has no uncommitted changes.");
            }
            print!("{diff}");
            Ok(DONE)
        }
        GitCommands::Undo {
            id,
            yes,
            partial,
            observed,
        } => {
            let all = git.checkpoints().await?;
            let to = id.map(|id| find_checkpoint(&all, &id)).transpose()?;
            // A checkpoint says which session is meant.
            let of = all.iter().find(|c| Some(c.checkpoint.id) == to);
            let session = of.map(|c| c.checkpoint.session_id).or(session);
            let Some(session) = session else {
                return nothing("Nothing to undo.");
            };
            let Some(preview) = git.undo_preview(session, to).await? else {
                return nothing("Nothing to undo.");
            };
            print!("{preview}");
            undo(&git, &preview, yes, partial, observed).await
        }
        GitCommands::Commit {
            yes,
            preview,
            message,
            json,
        } => {
            let plan = match session {
                Some(session) => {
                    let verifier = super::verify::verifier(config, &db, false)?;
                    let report = verifier.current_report().await;
                    let verdict = report.as_ref().map(Verdict::from).unwrap_or_default();
                    git.commit_plan(session, None, verdict).await?
                }
                None => None,
            };
            let Some(plan) = plan.filter(|plan| plan.selected().next().is_some()) else {
                return nothing("Nothing to commit.");
            };
            if !json {
                print!("{plan}");
            }
            if let Some(why) = plan.refusal() {
                eprintln!("Refused: {why}");
                return Ok(REFUSED);
            }
            let (message, without_model) = match message {
                Some(text) => (Message::typed(&text).context("the message is empty")?, None),
                None => {
                    let provider = crate::llm::provider::create_provider(config)?;
                    let router = config
                        .router
                        .enabled
                        .then(|| super::model_router(config, provider.as_ref()));
                    let mut agent =
                        AgentService::new(provider, context).with_git(Some(git.clone()));
                    if let Some(router) = router {
                        agent = agent.with_model_router(router);
                    }
                    agent.commit_message(&plan).await
                }
            };
            let warnings = plan.warnings(Some(&message));
            if json {
                let output = serde_json::json!({
                    "message": message.text(),
                    "message_note": without_model,
                    "plan": plan,
                    "warnings": warnings,
                });
                println!("{}", serde_json::to_string_pretty(&output)?);
                return Ok(DONE);
            }
            println!("\n{}", message.text());
            if let Some(why) = without_model {
                eprintln!("Note: this message is not the model's: {why}");
            }
            for warning in warnings {
                eprintln!("Warning: {warning}");
            }
            if preview {
                return Ok(DONE);
            }
            if !yes {
                eprintln!("Nothing was committed. Add --yes to do it.");
                return Ok(REFUSED);
            }
            Ok(
                match git.commit(&plan, &message, &plan.hash(&message)).await? {
                    CommitResult::Done(report) => {
                        println!("{report}");
                        DONE
                    }
                    CommitResult::Changed(_) => {
                        eprintln!("Refused: something changed meanwhile. Run the command again.");
                        REFUSED
                    }
                    CommitResult::Refused(why) => {
                        eprintln!("Refused: {why}");
                        REFUSED
                    }
                    CommitResult::Failed(output) => {
                        eprintln!("Nothing was committed:\n{output}");
                        ERROR
                    }
                },
            )
        }
    }
}

async fn undo(
    git: &GitService,
    preview: &UndoPreview,
    yes: bool,
    partial: bool,
    observed: bool,
) -> Result<u8> {
    let selected = preview.selected(observed);
    if selected.is_empty() {
        eprintln!("Nothing here can be undone as asked.");
        return Ok(REFUSED);
    }
    if !yes {
        eprintln!("Nothing was changed. Add --yes to do it.");
        return Ok(REFUSED);
    }
    let report = git.undo(preview, &selected, partial).await?;
    println!("{report}");
    if report.restored.is_empty() && !partial {
        eprintln!("--partial restores the other files.");
    }
    Ok(if report.not_restored.is_empty() {
        DONE
    } else {
        REFUSED
    })
}

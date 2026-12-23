//! `crustly verify` (docs/verification-engine.md §11): run the project's
//! checks, see how they stand, trust them, propose them. No model is used.

use crate::config::Config;
use crate::llm::agent::service::gate::{
    RunGate, Status, Step, Trust, TrustRequest, Verifier, VerifierParts, TRUST_WARNING,
};
use crate::verification::engine::{Event, Scope, Watcher};
use crate::verification::propose::Proposal;
use crate::verification::report::seconds;
use crate::verification::{Checks, Report};
use anyhow::{bail, Context, Result};
use clap::{Args, Subcommand};
use std::io::{IsTerminal, Write};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true)]
pub struct VerifyArgs {
    /// Ids or kinds of checks (default: all, also the manual ones)
    pub names: Vec<String>,

    /// Print the report as JSON
    #[arg(long)]
    pub json: bool,

    /// Trust the project's checks for this run. They run the project's code
    /// with your rights
    #[arg(long)]
    pub trust_verification: bool,

    #[command(subcommand)]
    pub operation: Option<VerifyCommands>,
}

#[derive(Subcommand, Debug)]
pub enum VerifyCommands {
    /// Show the last verdict, and each check with its source and trust
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Review the checks and trust them in this project
    Trust {
        /// Trust none of them any more
        #[arg(long)]
        withdraw: bool,
    },
    /// Propose .crustly/verification.toml from the commands /init found
    Init {
        /// Write it without asking
        #[arg(long)]
        yes: bool,
    },
    /// Put back what a formatter changed outside a request
    Restore,
}

/// Progress, one line for each check, on stderr.
pub(super) struct Progress;

impl Watcher for Progress {
    fn on(&self, event: Event) {
        match event {
            Event::Waiting => eprintln!("Waiting for another verification of this project..."),
            Event::Started { id, index, total } => eprintln!("▸ {id} ({index} of {total})"),
            Event::Finished(result) => eprintln!(
                "{} {} {} {}",
                result.outcome.mark(),
                result.check_id,
                result.outcome.as_str(),
                seconds(result.duration_ms)
            ),
            Event::Correcting { attempt, max } => {
                eprintln!("🔧 The model corrects the failures: {attempt} of {max}")
            }
        }
    }
}

/// Cancelled at the first Ctrl+C; the second ends Crustly.
pub(super) fn cancel_on_ctrl_c() -> CancellationToken {
    let cancel = CancellationToken::new();
    let token = cancel.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            eprintln!("Stopping...");
            token.cancel();
            if tokio::signal::ctrl_c().await.is_ok() {
                std::process::exit(130);
            }
        }
    });
    cancel
}

/// Run the command and return its exit code.
pub(super) async fn run(config: &Config, args: VerifyArgs) -> u8 {
    match execute(config, args).await {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:#}");
            1
        }
    }
}

/// The checks of the project in the current directory, without a model.
pub(super) fn verifier(
    config: &Config,
    db: &crate::db::Database,
    trust_all: bool,
) -> Result<Arc<Verifier>> {
    let mut tools = crate::llm::tools::ToolRegistry::new();
    tools.register(Arc::new(crate::llm::tools::bash::BashTool));
    tools.set_policy(config.security.to_policy().into());
    let directory = std::env::current_dir()?;
    let env = std::env::current_exe()
        .ok()
        .and_then(|program| crate::git::wrapper::environment(&program, &directory));
    Ok(Arc::new(Verifier::new(VerifierParts {
        config: config.verification.clone(),
        working_directory: directory,
        store: crate::db::repository::VerificationRepository::new(db.pool().clone()),
        registry: Arc::new(tools),
        callback: None,
        trust_all,
        watcher: Some(Arc::new(Progress)),
        key_variables: config.key_variables(),
        env: env.unwrap_or_default(),
    })))
}

async fn execute(config: &Config, args: VerifyArgs) -> Result<u8> {
    let db = crate::db::Database::connect(&config.database.path).await?;
    db.run_migrations().await?;
    let verifier = verifier(config, &db, args.trust_verification)?;
    match args.operation {
        None => check(verifier, args.names, args.json).await,
        Some(VerifyCommands::Status { json }) => {
            print!("{}", render_status(&verifier.status().await, json)?);
            Ok(0)
        }
        Some(VerifyCommands::Trust { withdraw }) => trust(&verifier, withdraw).await,
        Some(VerifyCommands::Init { yes }) => init(&verifier, yes),
        Some(VerifyCommands::Restore) => {
            println!("{}", restored(verifier.restore()?));
            Ok(0)
        }
    }
}

/// The scope that `names` ask for. An unknown name is an error.
pub(crate) fn scope(checks: &Checks, names: Vec<String>) -> Result<Scope, String> {
    if names.is_empty() {
        return Ok(Scope::All);
    }
    let known = |n: &&String| {
        let is = |c: &crate::verification::Check| c.id == **n || c.kind.as_str() == **n;
        checks.all.iter().any(is)
    };
    if let Some(name) = names.iter().find(|n| !known(n)) {
        let ids: Vec<&str> = checks.all.iter().map(|c| c.id.as_str()).collect();
        return Err(match ids.is_empty() {
            true => format!("no check is named `{name}`: this project has none"),
            false => format!("no check is named `{name}`; there are: {}", ids.join(", ")),
        });
    }
    Ok(Scope::Named(names))
}

async fn check(verifier: Arc<Verifier>, names: Vec<String>, json: bool) -> Result<u8> {
    let checks = verifier.checks();
    if let Some(error) = checks.error {
        bail!(error);
    }
    let scope = scope(&checks, names).map_err(anyhow::Error::msg)?;
    let cancel = cancel_on_ctrl_c();
    let mut gate = RunGate::on_demand(verifier, scope, None, false);
    let report: Report = match gate.check(None, &Default::default(), None, &cancel).await {
        Ok(Step::Accept(report)) => *report.unwrap_or_default(),
        Ok(Step::Correct(_)) => unreachable!("a check on demand corrects nothing"),
        Err(_) => return Ok(130),
    };
    match json {
        true => {
            let report = serde_json::json!({ "verification": report });
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        false => println!("{report}"),
    }
    Ok(report.verdict.exit_code())
}

pub(crate) fn render_status(status: &Status, json: bool) -> Result<String> {
    let trust = |trust: &Trust| match trust {
        Trust::Trusted => "trusted".to_string(),
        Trust::AllowBash => "trusted by [security] allow_bash".to_string(),
        Trust::NotTrusted => "not trusted".to_string(),
        Trust::Denied(why) => format!("denied: {why}"),
    };
    if json {
        let checks: Vec<_> = status
            .checks
            .iter()
            .map(|(c, t)| {
                serde_json::json!({
                    "id": c.id, "kind": c.kind, "command": c.command(), "cwd": c.cwd,
                    "auto": c.auto, "required": c.required, "source": c.source,
                    "trust": trust(t),
                })
            })
            .collect();
        let all = serde_json::json!({
            "root": status.root, "stale": status.stale, "verification": status.report,
            "checks": checks, "error": status.error,
        });
        return Ok(serde_json::to_string_pretty(&all)? + "\n");
    }
    let mut text = format!("Project: {}\n", status.root.display());
    match &status.report {
        Some(report) => {
            let stale = match status.stale {
                true => " (STALE: files changed since)",
                false => "",
            };
            text.push_str(&format!("Last{stale}: {report}\n"));
        }
        None => text.push_str("Never verified.\n"),
    }
    if let Some(error) = &status.error {
        text.push_str(&format!("\nVerification is off: {error}\n"));
    }
    if !status.checks.is_empty() {
        text.push_str("\nChecks:\n");
    } else if status.error.is_none() {
        text.push_str("\nNo checks. `crustly verify init` proposes some.\n");
    }
    for (check, state) in &status.checks {
        let auto = if check.auto { "automatic" } else { "manual" };
        let required = if check.required { "" } else { ", optional" };
        text.push_str(&format!(
            "  {} ({}, {auto}{required}): {}\n      $ {}\n      from {}\n",
            check.id,
            check.kind.as_str(),
            trust(state),
            crate::verification::output::plain(&check.command()).replace('\n', "⏎"),
            check.source
        ));
    }
    for (command, why) in &status.unusable {
        text.push_str(&format!("  Not used: {command}: {why}\n"));
    }
    Ok(crate::verification::output::plain(&text))
}

/// What `verify restore` did.
pub(crate) fn restored(done: Option<(Vec<String>, Vec<String>)>) -> String {
    let Some((restored, left)) = done else {
        return "There is nothing to restore.".to_string();
    };
    let mut lines = Vec::new();
    if !restored.is_empty() {
        lines.push(format!("Restored: {}", restored.join(", ")));
    }
    if !left.is_empty() {
        lines.push(format!("Left alone, changed since: {}", left.join(", ")));
    }
    lines.join("\n")
}

/// Trust is given by a person at a terminal, not by a script.
async fn trust(verifier: &Verifier, withdraw: bool) -> Result<u8> {
    if withdraw {
        let n = verifier.withdraw_trust().await?;
        println!("{n} trusted commands forgotten.");
        return Ok(0);
    }
    let status = verifier.status().await;
    if let Some(error) = status.error {
        bail!(error);
    }
    let new = status
        .checks
        .into_iter()
        .filter(|(_, t)| *t != Trust::Trusted);
    let request = TrustRequest {
        root: status.root,
        checks: new.map(|(check, _)| check).collect(),
    };
    if request.checks.is_empty() {
        println!("Nothing to trust: there is no check, or all are trusted already.");
        return Ok(0);
    }
    for line in request.describe() {
        println!("{line}");
    }
    println!("\n{TRUST_WARNING}");
    // What was shown is what is trusted.
    let hash = |c: &crate::verification::Check| c.hash(&request.root);
    let shown: Vec<String> = request.checks.iter().map(hash).collect();
    if !confirm("Trust them in this project?")? {
        println!("Nothing was trusted.");
        return Ok(1);
    }
    if request.checks.iter().map(hash).ne(shown) {
        bail!("a check changed meanwhile; look again");
    }
    verifier.trust(&request.checks).await?;
    println!("Trusted. A changed command asks again.");
    Ok(0)
}

fn init(verifier: &Verifier, yes: bool) -> Result<u8> {
    let proposal = Proposal::new(verifier.root()).map_err(anyhow::Error::msg)?;
    println!("{}", proposal.text);
    for warning in &proposal.warnings {
        eprintln!("⚠ {warning}");
    }
    if !yes && !confirm(&format!("Write {}?", crate::verification::config::FILE))? {
        println!("Nothing was written.");
        return Ok(1);
    }
    let written = proposal.commit(verifier.root())?;
    println!("Written: {}", written.join(", "));
    println!("`crustly verify trust` lets them run.");
    Ok(0)
}

fn confirm(question: &str) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("this asks a question: run it in a terminal");
    }
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin()
        .read_line(&mut answer)
        .context("no answer")?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

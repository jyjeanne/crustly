//! `crustly project init | map | status | clean`
//! (docs/project-intelligence.md §11).

use crate::config::{Config, MapFocus};
use crate::llm::agent::project_annotator;
use crate::llm::provider::Provider;
use crate::project::init::{
    self, Decision, FileAction, InitConfig, Item, ItemKind, ManualEdit, Plan,
};
use crate::project::map::{self, MapRequest, MapService};
use crate::project::profile::RunProof;
use crate::project::report::{self, ModelUse, RunFacts};
use crate::project::{check, dangerous, discovery, index, root, symbols, write};
use crate::project::{ProjectError, StopSignal};
use clap::{Args, Subcommand, ValueEnum};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Time limit of one command run by `--verify-commands`.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(600);
const USAGE: u8 = 2;

#[derive(Subcommand, Debug)]
pub enum ProjectCommands {
    /// Analyse the repository; write a block in AGENTS.md and
    /// .crustly/project.json
    Init(Box<InitArgs>),
    /// Show the most relevant types and functions, ranked
    Map(MapArgs),
    /// Show whether the profile is up to date, and the index
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Delete the repo map's index, and nothing else
    Clean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum OutputTarget {
    AgentsMd,
    ProjectJson,
}

#[derive(Args, Debug, Clone, Default)]
pub struct InitArgs {
    /// Project root (default: the nearest ancestor with .git, or the
    /// highest with a manifest)
    #[arg(long)]
    pub root: Option<PathBuf>,
    /// What to write [default: agents-md,project-json]
    #[arg(long, value_enum, value_delimiter = ',')]
    pub output: Vec<OutputTarget>,
    /// Show the result; write nothing
    #[arg(long)]
    pub dry_run: bool,
    /// Show the changes; write nothing
    #[arg(long)]
    pub diff: bool,
    /// Exit 1 if the artifacts are stale; write nothing
    #[arg(long, conflicts_with_all = ["yes", "verify_commands"])]
    pub check: bool,
    /// Accept everything except model-written descriptions
    #[arg(long)]
    pub yes: bool,
    /// With --yes, accept model-written descriptions too
    #[arg(long, requires = "yes", conflicts_with = "no_llm")]
    pub accept_inferred: bool,
    /// Make no model call
    #[arg(long)]
    pub no_llm: bool,
    /// Provider for descriptions (default: the main one)
    #[arg(long)]
    pub provider: Option<String>,
    /// Run the commands found, asking for each. They are not isolated.
    #[arg(long, conflicts_with_all = ["dry_run", "diff"])]
    pub verify_commands: bool,
    /// Only analyse matching files (manifests are always read)
    #[arg(long, value_name = "GLOB")]
    pub include: Vec<String>,
    /// Leave matching files out; wins over --include
    #[arg(long, value_name = "GLOB")]
    pub exclude: Vec<String>,
    #[arg(long, value_name = "N")]
    pub max_files: Option<u64>,
    /// For example 200MB
    #[arg(long, value_name = "SIZE", value_parser = parse_bytes)]
    pub max_bytes: Option<u64>,
    /// Model tokens for descriptions
    #[arg(long, value_name = "N")]
    pub max_tokens: Option<u64>,
    /// For example 5m
    #[arg(long, value_name = "TIME", value_parser = parse_duration)]
    pub timeout: Option<Duration>,
    /// Ignore the index and rewrite descriptions
    #[arg(long)]
    pub refresh: bool,
    #[arg(long, conflicts_with = "quiet")]
    pub json: bool,
    #[arg(long)]
    pub quiet: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct MapArgs {
    /// Paths or symbol names to rank around
    pub focus: Vec<String>,
    /// Token budget
    #[arg(long, value_name = "N", default_value_t = 2048)]
    pub max_tokens: u32,
    #[arg(long)]
    pub include_tests: bool,
    /// Show why each symbol was ranked
    #[arg(long)]
    pub explain: bool,
    /// Ignore the index
    #[arg(long)]
    pub refresh: bool,
    #[arg(long)]
    pub json: bool,
}

fn parse_bytes(text: &str) -> Result<u64, String> {
    crate::config::project::parse_bytes(text).ok_or_else(|| "expected a size such as 200MB".into())
}

fn parse_duration(text: &str) -> Result<Duration, String> {
    crate::config::project::parse_duration(text)
        .ok_or_else(|| "expected a duration such as 5m".into())
}

/// Run a `project` command and give the process exit code.
pub async fn run(config: &Config, model: Option<&str>, command: ProjectCommands) -> u8 {
    let result = match command {
        ProjectCommands::Init(args) => init_command(config, model, *args).await,
        ProjectCommands::Map(args) => map_command(config, args).await,
        ProjectCommands::Status { json } => status_command(config, json).await,
        ProjectCommands::Clean => clean_command(),
    };
    match result {
        Ok(code) => code,
        Err(err) => {
            eprintln!("Error: {err}");
            err.exit_code()
        }
    }
}

fn usage(message: &str) -> u8 {
    eprintln!("error: {message}");
    USAGE
}

fn current_root(explicit: Option<&Path>) -> Result<PathBuf, ProjectError> {
    let here =
        std::env::current_dir().map_err(|e| ProjectError::NoRoot(format!("the current ({e})")))?;
    root::find_root(&here, explicit)
}

/// What a run may do, from the configuration and the command line.
pub fn init_config(config: &Config, args: &InitArgs) -> InitConfig {
    let mut inventory = config.map_inventory();
    // What the map covers does not change with the options of one run.
    let map = config.repo_map.enabled.then(|| inventory.clone());
    if let Some(n) = args.max_files {
        inventory.max_files = usize::try_from(n).unwrap_or(usize::MAX);
    }
    if let Some(n) = args.max_bytes {
        inventory.max_bytes = n;
    }
    inventory.include.clone_from(&args.include);
    inventory.exclude.extend(args.exclude.iter().cloned());
    let writes = |target: OutputTarget, name: &str| {
        if args.output.is_empty() {
            config.project_init.output.iter().any(|o| o == name)
        } else {
            args.output.contains(&target)
        }
    };
    InitConfig {
        agents_md: writes(OutputTarget::AgentsMd, "agents-md"),
        project_json: writes(OutputTarget::ProjectJson, "project-json"),
        block_max_tokens: u32::try_from(config.project_init.block_max_tokens).unwrap_or(800),
        inventory,
        map,
        refresh: args.refresh,
    }
}

/// Cancelled by Ctrl-C.
fn stop_on_ctrl_c(timeout: Duration) -> StopSignal {
    let stop = StopSignal::within(timeout);
    let cancel = stop.cancel.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            cancel.cancel();
        }
    });
    stop
}

async fn init_command(
    config: &Config,
    model: Option<&str>,
    args: InitArgs,
) -> Result<u8, ProjectError> {
    let started = Instant::now();
    let dry = args.dry_run || args.diff;
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let settled = args.yes || dry || args.check;
    if args.json && !settled {
        return Ok(usage(
            "--json needs --yes, --dry-run, --diff or --check: the review uses the screen",
        ));
    }
    if args.verify_commands && !terminal {
        return Ok(usage(
            "--verify-commands needs a terminal: each command is approved",
        ));
    }
    if !settled && !terminal {
        return Ok(usage(
            "without a terminal, use --yes, --dry-run, --diff or --check",
        ));
    }
    let init_config = init_config(config, &args);
    if !init_config.agents_md && !init_config.project_json {
        return Ok(usage("nothing to write: `output` is empty"));
    }

    let root = current_root(args.root.as_deref())?;
    let timeout = args
        .timeout
        .unwrap_or(Duration::from_secs(config.project_init.timeout));
    let stop = stop_on_ctrl_c(timeout);
    if args.check {
        return check_command(&root, init_config, &args, &stop).await;
    }
    let ask = Ask { stop: stop.clone() };
    let say = |text: &str| {
        if !args.quiet {
            eprintln!("{text}");
        }
    };

    let lock = if dry { None } else { Some(write::lock(&root)?) };
    if let Some(warning) = lock.as_ref().and_then(|l| l.warning.as_ref()) {
        say(&format!("Warning: {warning}"));
    }
    if let Some(run) = write::interrupted(&root).filter(|_| !dry) {
        let what = run.describe();
        if args.yes {
            say(&format!(
                "Warning: an earlier run was interrupted while writing: {what}. Its backup is \
                 kept; run without --yes to restore it."
            ));
        } else {
            println!("An earlier run was interrupted while writing: {what}");
            match ask
                .choice(
                    "[r]estore the originals, [k]eep the files as they are, [q]uit",
                    "rkq",
                )
                .await?
            {
                'r' => {
                    for file in write::restore(&root, &run)? {
                        println!("{file} was changed since: left as it is");
                    }
                }
                'k' => write::dismiss(&root, &run)?,
                _ => return Ok(0),
            }
        }
    }

    let mut plan = init::prepare(&root, init_config, !dry, &stop).await?;
    plan.warnings.extend(config.ignored_keys.iter().cloned());
    let timed_out = plan.profile.truncated.iter().any(|t| t == "timeout");
    if timed_out && args.yes {
        return Err(ProjectError::Timeout);
    }
    if plan.existing.claude_only && !settled {
        println!("There is a CLAUDE.md and no AGENTS.md.");
        let question =
            "[a] create AGENTS.md (recommended; CLAUDE.md can include it with `@AGENTS.md`), \
             [c] put the block in CLAUDE.md";
        if ask.choice(question, "ac").await? == 'c' {
            write::check_writable(&root, &["CLAUDE.md".to_string()])?;
            plan.existing.use_claude_md(&root)?;
        }
    }

    let mut facts = RunFacts {
        dry,
        ..Default::default()
    };
    let describe = !args.no_llm && (!args.yes || args.accept_inferred);
    if describe && !plan.undescribed().is_empty() {
        let provider = match (&args.provider, provider(config, args.provider.as_deref())) {
            (_, Ok(provider)) => Some(provider),
            (Some(name), Err(err)) => {
                return Ok(usage(&format!("--provider {name}: {err:#}")));
            }
            (None, Err(_)) => {
                facts
                    .warnings
                    .push("no provider is configured: no descriptions".to_string());
                None
            }
        };
        if let Some(provider) = provider {
            facts.model = Some(
                describe_components(
                    &mut plan,
                    &provider,
                    model,
                    args.max_tokens.unwrap_or(config.project_init.max_tokens),
                    &stop,
                    &say,
                    &mut facts.warnings,
                )
                .await,
            );
        }
    }
    if stop.cancelled() {
        return Err(ProjectError::Interrupted);
    }

    if args.verify_commands {
        verify_commands(&mut plan, config, &ask).await?;
    }
    if !settled && !review(&mut plan, &ask).await? {
        println!("Nothing was written.");
        return Ok(0);
    }
    if args.yes && !args.accept_inferred {
        plan.drop_new_descriptions();
    }

    if stop.cancelled() {
        return Err(ProjectError::Interrupted);
    }
    if let Some(lock) = &lock {
        facts.written = plan.commit(lock)?;
    }
    facts.elapsed = started.elapsed();
    if args.json {
        let mut value = report::json(&plan, &facts);
        if args.diff {
            value["diff"] = diffs(&plan).into();
        }
        println!("{value:#}");
    } else if args.diff {
        let text = diffs(&plan);
        print!(
            "{}",
            if text.is_empty() {
                "No changes.\n"
            } else {
                &text
            }
        );
    } else if !args.quiet {
        print!("{}", report::text(&plan, &facts));
        if args.dry_run {
            for file in plan.files() {
                if file.block_tokens.is_some() && file.action != FileAction::Proposed {
                    println!(
                        "\n--- {} ---\n{}",
                        file.path,
                        String::from_utf8_lossy(&file.after)
                    );
                }
            }
        }
    } else {
        for warning in plan.warnings.iter().chain(&facts.warnings) {
            eprintln!("Warning: {warning}");
        }
    }
    Ok(0)
}

fn provider(config: &Config, name: Option<&str>) -> anyhow::Result<Arc<dyn Provider>> {
    match name {
        Some(name) => crate::llm::provider::create_named_provider(config, name),
        None => crate::llm::provider::create_provider(config),
    }
}

#[allow(clippy::too_many_arguments)]
async fn describe_components(
    plan: &mut Plan,
    provider: &Arc<dyn Provider>,
    model: Option<&str>,
    max_tokens: u64,
    stop: &StopSignal,
    say: &impl Fn(&str),
    warnings: &mut Vec<String>,
) -> ModelUse {
    if let Some(notice) = project_annotator::notice(plan, provider.as_ref()) {
        say(&notice);
    }
    let model = model.unwrap_or(provider.default_model()).to_string();
    let cache = plan
        .config
        .map
        .as_ref()
        .map(|options| MapService::shared(&plan.root, options));
    let done =
        project_annotator::annotate(plan, provider, &model, cache.as_deref(), max_tokens, stop)
            .await;
    if done.refused > 0 {
        warnings.push(format!(
            "{} descriptions were dropped: not plain text",
            done.refused
        ));
    }
    warnings.extend(done.warnings);
    ModelUse {
        name: done.model,
        local: done.local,
        described: done.described,
        input_tokens: done.input_tokens,
        output_tokens: done.output_tokens,
    }
}

pub fn diffs(plan: &Plan) -> String {
    plan.files()
        .iter()
        .filter(|f| matches!(f.action, FileAction::Created | FileAction::Updated))
        .map(|f| init::unified_diff(&f.path, f.before.as_deref().unwrap_or_default(), &f.after))
        .collect()
}

async fn check_command(
    root: &Path,
    config: InitConfig,
    args: &InitArgs,
    stop: &StopSignal,
) -> Result<u8, ProjectError> {
    let result = run_check(root, config, stop).await?;
    if args.json {
        println!("{:#}", serde_json::to_value(&result).expect("plain data"));
    } else if !args.quiet {
        for note in &result.notes {
            println!("note: {note}");
        }
        if result.differences.is_empty() {
            println!("The project profile is up to date.");
        } else {
            println!("The project profile is stale:");
            for difference in &result.differences {
                println!("  {difference}");
            }
            println!("Run `crustly project init` to update it.");
        }
    }
    Ok(u8::from(!result.differences.is_empty()))
}

/// Compare the committed artifacts with discovery. No map, no model.
pub async fn run_check(
    root: &Path,
    config: InitConfig,
    stop: &StopSignal,
) -> Result<check::CheckResult, ProjectError> {
    let (root, stop) = (root.to_path_buf(), stop.clone());
    tokio::task::spawn_blocking(move || {
        let found = discovery::discover(&root, &config.inventory, &stop)?;
        if stop.cancelled() {
            return Err(ProjectError::Interrupted);
        }
        if found.profile.truncated.iter().any(|t| t == "timeout") {
            return Err(ProjectError::Timeout);
        }
        let mut existing = init::Existing::read(&root)?;
        existing.read_nested(&root, &found.profile)?;
        Ok(check::check(&root, &config, &existing, &found))
    })
    .await
    .map_err(|e| ProjectError::Discovery(e.to_string()))?
}

/// Questions on the terminal that Ctrl-C interrupts.
struct Ask {
    stop: StopSignal,
}

impl Ask {
    async fn line(&self, prompt: &str) -> Result<String, ProjectError> {
        print!("{prompt} ");
        let _ = std::io::stdout().flush();
        let (sender, receiver) = tokio::sync::oneshot::channel();
        // Not a tokio task: the runtime would wait for it when it stops.
        std::thread::spawn(move || {
            let mut line = String::new();
            let read = std::io::stdin().read_line(&mut line);
            let _ = sender.send(read.ok().filter(|n| *n > 0).map(|_| line));
        });
        tokio::select! {
            line = receiver => match line {
                Ok(Some(line)) => Ok(line.trim().to_string()),
                // End of input: nobody is there to approve.
                _ => Err(ProjectError::Interrupted),
            },
            () = self.stop.cancel.cancelled() => {
                println!();
                Err(ProjectError::Interrupted)
            }
        }
    }

    async fn choice(&self, prompt: &str, letters: &str) -> Result<char, ProjectError> {
        loop {
            let answer = self.line(&format!("{prompt}:")).await?.to_lowercase();
            match answer.chars().next() {
                Some(c) if letters.contains(c) => return Ok(c),
                _ => println!("Answer with one of: {}", spaced(letters)),
            }
        }
    }

    /// Anything but a yes is a no.
    async fn yes(&self, prompt: &str) -> Result<bool, ProjectError> {
        let answer = self.line(&format!("{prompt} [y/N]")).await?;
        Ok(matches!(answer.to_lowercase().as_str(), "y" | "yes"))
    }
}

fn spaced(letters: &str) -> String {
    let letters: Vec<String> = letters.chars().map(String::from).collect();
    letters.join(", ")
}

/// One item of the review, on one or more lines.
pub fn item_text(item: &Item) -> String {
    let place = if item.subject == "." {
        String::new()
    } else {
        format!("{}: ", item.subject)
    };
    let key = &item.key;
    let mark = item.evidence.mark();
    let mut text = match item.kind {
        ItemKind::Added | ItemKind::Description => format!(
            "{mark} {place}{key}: {}",
            item.new.as_deref().unwrap_or_default()
        ),
        ItemKind::Modified => format!(
            "{mark} {place}{key}: {}  (was: {})",
            item.new.as_deref().unwrap_or_default(),
            item.old.as_deref().unwrap_or_default()
        ),
        ItemKind::Removed => format!(
            "{mark} {place}{key}: {}",
            item.old.as_deref().unwrap_or_default()
        ),
    };
    text.push_str(&format!("   [{}]", item.source));
    for alternative in &item.alternatives {
        text.push_str(&format!("\n      also: {alternative}"));
    }
    text
}

pub fn item_title(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Added => "Added",
        ItemKind::Modified => "Modified",
        ItemKind::Removed => "Removed",
        ItemKind::Description => "Descriptions, written by a model: check them",
    }
}

/// A hand-edited block: what the user changed, and what this run would.
pub fn manual_edit_text(edit: &ManualEdit) -> String {
    let mut text = String::new();
    if let Some(base) = &edit.base {
        text.push_str("Your changes to it:\n");
        text.push_str(&init::unified_diff(
            &edit.path,
            base.as_bytes(),
            edit.current.as_bytes(),
        ));
    }
    text.push_str("What this run would change:\n");
    text.push_str(&init::unified_diff(
        &edit.path,
        edit.current.as_bytes(),
        edit.new.as_bytes(),
    ));
    text
}

/// Stage 7. `false` when the user quits.
async fn review(plan: &mut Plan, ask: &Ask) -> Result<bool, ProjectError> {
    if plan.profile.truncated.iter().any(|t| t == "timeout") {
        println!("Discovery ran out of time: this result is partial.");
    }
    let items = plan.items();
    let mut last = None;
    for item in &items {
        if last != Some(item.kind) {
            println!("\n{}", item_title(item.kind));
            last = Some(item.kind);
        }
        println!("  {}", item_text(item));
    }
    if !items.is_empty() {
        println!();
        match ask
            .choice("[a]ccept all, [c]hoose one by one, [q]uit", "acq")
            .await?
        {
            'a' => {}
            'c' => {
                for item in &items {
                    println!("\n{}", item_text(item));
                    loop {
                        let letters = if item.kind == ItemKind::Removed {
                            ("[y] remove, [n] keep, [q]uit", "ynq")
                        } else {
                            ("[y]es, [n]o, [e]dit, [q]uit", "yneq")
                        };
                        let decision = match ask.choice(letters.0, letters.1).await? {
                            'y' => Decision::Accept,
                            'n' => Decision::Decline,
                            'e' => Decision::Edit(ask.line("New value:").await?),
                            _ => return Ok(false),
                        };
                        match plan.decide(item, decision) {
                            Ok(()) => break,
                            Err(reason) => println!("{reason}"),
                        }
                    }
                }
            }
            _ => return Ok(false),
        }
    }
    for question in plan.profile.unresolved.clone() {
        loop {
            println!("\n{}", question.question);
            let answer = ask.line("Command (empty to skip):").await?;
            if answer.is_empty() {
                break;
            }
            match plan.answer(&question.id, &answer) {
                Ok(()) => break,
                Err(reason) => println!("{reason}"),
            }
        }
    }
    for path in plan.nested_proposals() {
        if ask.yes(&format!("\nCreate {path}?")).await? {
            write::check_writable(&plan.root, std::slice::from_ref(&path))?;
            plan.approved.insert(path);
        }
    }
    for edit in plan.manual_edits() {
        println!(
            "\nThe block in {} was edited by hand.\n{}",
            edit.path,
            manual_edit_text(&edit)
        );
        if ask.yes("Replace it and lose these edits?").await? {
            plan.approved.insert(edit.path);
        }
    }
    let changes: Vec<_> = plan
        .files()
        .into_iter()
        .filter(|f| matches!(f.action, FileAction::Created | FileAction::Updated))
        .collect();
    if changes.is_empty() {
        return Ok(true);
    }
    println!("\nTo write:");
    for file in &changes {
        let what = match (file.action, file.inserted_at) {
            (FileAction::Created, _) => "new file".to_string(),
            (_, Some(line)) => format!("new block at line {line}"),
            _ => "updated".to_string(),
        };
        println!("  {}  {what}", file.path);
    }
    loop {
        match ask
            .choice("[w]rite, show the [d]iff, [q]uit", "wdq")
            .await?
        {
            'w' => return Ok(true),
            'd' => println!("{}", diffs(plan)),
            _ => return Ok(false),
        }
    }
}

/// `--verify-commands`: run what the user approves, one by one.
async fn verify_commands(plan: &mut Plan, config: &Config, ask: &Ask) -> Result<(), ProjectError> {
    let policy = config.security.to_policy();
    let candidates: Vec<(usize, String, PathBuf, String)> = plan
        .profile
        .findings
        .iter()
        .enumerate()
        .filter(|(_, f)| f.category == "command")
        .filter(|(_, f)| f.evidence() != crate::project::profile::Evidence::Executed)
        .filter(|(_, f)| {
            let action = f.name().split('.').next().unwrap_or_default();
            matches!(action, "build" | "test" | "lint" | "format")
        })
        .filter_map(|(i, f)| {
            let run = f.text("run")?.to_string();
            let cwd = f.text("cwd").unwrap_or(".");
            // A workflow expression is not a command yet.
            let ready = !run.contains("${{") && !dangerous::is_dangerous(&run);
            let source = f.sources.first().map(ToString::to_string);
            ready.then(|| (i, run, plan.root.join(cwd), source.unwrap_or_default()))
        })
        .collect();
    if candidates.is_empty() {
        println!("There is no command to verify.");
        return Ok(());
    }
    println!(
        "\nCommands run as you, on this machine. Crustly does not isolate them and does not \
         block the network."
    );
    for (index, run, directory, source) in candidates {
        let inputs = serde_json::json!({ "command": run });
        if let crate::llm::tools::sandbox::PolicyDecision::Deny(reason) =
            policy.evaluate("bash", &inputs)
        {
            println!("Not run: `{run}`: {reason}");
            continue;
        }
        // Without the `.` that stands for the root.
        let shown: PathBuf = directory.components().collect();
        println!("\n  {run}\n  in {}   [{source}]", shown.display());
        if !ask.yes("Run it?").await? {
            continue;
        }
        let status = run_command(&run, &directory, &ask.stop).await?;
        match status {
            Ok(status) => match RunProof::from_exit_status(&status) {
                Some(proof) => {
                    let finding = &mut plan.profile.findings[index];
                    let hash = init::sources_hash(&plan.root, finding);
                    finding.mark_executed(proof, hash);
                    println!("✔ {run}");
                }
                None => println!("Failed ({status}): `{run}` keeps its level"),
            },
            Err(reason) => println!("Failed: {reason}"),
        }
    }
    Ok(())
}

/// Run one approved command in its own process group, killed at the end so
/// that nothing it started stays behind.
async fn run_command(
    command: &str,
    directory: &Path,
    stop: &StopSignal,
) -> Result<Result<std::process::ExitStatus, String>, ProjectError> {
    let (shell, flag) = if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    };
    let mut process = tokio::process::Command::new(shell);
    process
        .arg(flag)
        .arg(command)
        .current_dir(directory)
        .stdin(std::process::Stdio::null())
        // Standard output is for the report.
        .stdout(std::io::stderr())
        .kill_on_drop(true);
    #[cfg(unix)]
    process.process_group(0);
    let mut child = match process.spawn() {
        Ok(child) => child,
        Err(err) => return Ok(Err(err.to_string())),
    };
    let id = child.id();
    let result = tokio::select! {
        status = child.wait() => Ok(status.map_err(|e| e.to_string())),
        () = tokio::time::sleep(COMMAND_TIMEOUT) => {
            Ok(Err(format!("no result after {} minutes", COMMAND_TIMEOUT.as_secs() / 60)))
        }
        () = stop.cancel.cancelled() => Err(ProjectError::Interrupted),
    };
    if let Some(id) = id {
        let killer = if cfg!(windows) {
            std::process::Command::new("taskkill")
                .args(["/T", "/F", "/PID", &id.to_string()])
                .output()
        } else {
            std::process::Command::new("kill")
                .args(["-KILL", "--", &format!("-{id}")])
                .output()
        };
        // Usually there is no one left to kill.
        let _ = killer;
    }
    result
}

/// Why there is no map, when it cannot be made.
pub fn map_unavailable(config: &Config) -> Option<&'static str> {
    if !cfg!(feature = "repo-map") {
        Some("this build has no repo map (cargo feature `repo-map`)")
    } else if !config.repo_map.enabled {
        Some("the repo map is turned off ([repo_map] enabled = false)")
    } else {
        None
    }
}

async fn map_command(config: &Config, args: MapArgs) -> Result<u8, ProjectError> {
    if let Some(reason) = map_unavailable(config) {
        return Err(ProjectError::Discovery(reason.to_string()));
    }
    let root = current_root(None)?;
    let here = std::env::current_dir().unwrap_or_else(|_| root.clone());
    let mut focus = Vec::new();
    for item in &args.focus {
        match map::focus_item(&root, &here, item) {
            Ok(item) => focus.push(item),
            Err(reason) => return Ok(usage(&reason)),
        }
    }
    let stop = stop_on_ctrl_c(Duration::from_secs(config.project_init.timeout));
    let service = MapService::shared(&root, &config.map_inventory());
    let request = MapRequest {
        budget: args.max_tokens,
        focus,
        include_tests: args.include_tests || config.repo_map.include_tests,
        explain: args.explain,
        refresh: args.refresh,
        ..Default::default()
    };
    let output = service.map(&request, &stop).await?;
    if args.json {
        println!("{:#}", serde_json::to_value(&output).expect("plain data"));
    } else if args.explain {
        for note in &output.notes {
            println!("{note}");
        }
        print!("{}", output.explanation());
    } else if output.text.is_empty() {
        eprintln!("The budget of {} tokens is too small.", args.max_tokens);
    } else {
        println!("{}", output.text);
    }
    if !output.truncated.is_empty() {
        eprintln!("Limits reached: {}", output.truncated.join(", "));
    }
    Ok(0)
}

async fn status_command(config: &Config, json: bool) -> Result<u8, ProjectError> {
    let root = current_root(None)?;
    let stop = stop_on_ctrl_c(Duration::from_secs(config.project_init.timeout));
    let init_config = init_config(config, &InitArgs::default());
    let exists = root.join(init::PROFILE_PATH).is_file();
    let (state, differences) = if exists {
        match run_check(&root, init_config.clone(), &stop).await {
            Ok(result) if result.differences.is_empty() => ("up to date", Vec::new()),
            Ok(result) => ("stale", result.differences),
            Err(ProjectError::Interrupted) => return Err(ProjectError::Interrupted),
            Err(err) => ("unusable", vec![err.to_string()]),
        }
    } else {
        ("none", Vec::new())
    };
    let inventory = {
        let (root, options, stop) = (root.clone(), init_config.inventory, stop.clone());
        tokio::task::spawn_blocking(move || crate::project::inventory::scan(&root, &options, &stop))
            .await
            .map_err(|e| ProjectError::Discovery(e.to_string()))??
    };
    let mut languages: std::collections::BTreeMap<&str, (usize, bool)> = Default::default();
    for language in inventory
        .files
        .iter()
        .filter_map(|f| f.language)
        .filter(|l| l.is_code())
    {
        languages
            .entry(language.as_str())
            .or_insert((0, symbols::supports(language)))
            .0 += 1;
    }
    let index = index::index_path(&root);
    let metadata = std::fs::metadata(&index).ok();
    // Recent writes are in the `-wal` file until SQLite merges them.
    let pending = std::fs::metadata(index.with_extension("db-wal")).map_or(0, |m| m.len());
    let size = metadata.as_ref().map(|m| m.len() + pending);
    let age = metadata
        .and_then(|m| m.modified().ok())
        .and_then(|m| m.elapsed().ok())
        .map(|d| d.as_secs());
    if json {
        let languages: Vec<_> = languages
            .iter()
            .map(|(name, (files, outlined))| {
                serde_json::json!({"name": name, "files": files, "outlined": outlined})
            })
            .collect();
        let value = serde_json::json!({
            "profile": state,
            "differences": differences,
            "index": size.map(|bytes| serde_json::json!({"bytes": bytes, "age_seconds": age})),
            "map": map_unavailable(config).unwrap_or("on"),
            "languages": languages,
        });
        println!("{value:#}");
        return Ok(0);
    }
    println!("Project:   {}", super::display_path(&root));
    println!("Profile:   {state}");
    for difference in differences {
        println!("             {difference}");
    }
    match size {
        Some(bytes) => {
            println!(
                "Index:     {:.1} MB, updated {} ago",
                bytes as f64 / 1e6,
                match age.unwrap_or(0) {
                    s if s < 120 => format!("{s} s"),
                    s if s < 7_200 => format!("{} min", s / 60),
                    s if s < 172_800 => format!("{} h", s / 3_600),
                    s => format!("{} days", s / 86_400),
                }
            );
            if bytes > index::LARGE_INDEX_BYTES {
                println!("             large; `crustly project clean` deletes it");
            }
        }
        None => println!("Index:     none"),
    }
    match map_unavailable(config) {
        Some(reason) => println!("Repo map:  {reason}"),
        None if config.repo_map.focus == MapFocus::Off => println!("Repo map:  no tool"),
        None => println!("Repo map:  on"),
    }
    println!("Languages:");
    for (name, (files, outlined)) in languages {
        let note = if outlined { "" } else { "  (paths only)" };
        println!("  {name:<12} {files:>6} files{note}");
    }
    Ok(0)
}

fn clean_command() -> Result<u8, ProjectError> {
    let root = current_root(None)?;
    let deleted = index::clean(&root).map_err(|e| ProjectError::Write(e.to_string()))?;
    println!(
        "{}",
        if deleted {
            "The index was deleted. It is built again when a map is needed."
        } else {
            "There is no index."
        }
    );
    Ok(0)
}

use anyhow::Result;
use clap::Parser;
use crustly::{cli, logging};
use std::process::ExitCode;

/// What Linux and macOS give a main thread.
const STACK_SIZE: usize = 8 * 1024 * 1024;

fn main() -> Result<ExitCode> {
    // In the processes the agent starts, `git` is this program: it judges the
    // operation and hands over to the real git (docs/git-checkpoints.md §8.1).
    if let Some(code) = crustly::git::wrapper::stand_in() {
        return Ok(code);
    }
    // Windows gives the main thread 1 MiB of stack, less than the commands
    // need in a debug build: they run on a thread whose size is ours.
    let commands = std::thread::Builder::new()
        .name("crustly".to_string())
        .stack_size(STACK_SIZE)
        .spawn(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(run())
        })?;
    commands
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

async fn run() -> Result<ExitCode> {
    // Parse CLI arguments first to check for debug flag
    let cli_args = cli::Cli::parse();

    // Initialize logging based on debug flag
    // - Debug mode OFF: No log files created, silent logging
    // - Debug mode ON: Creates log files in .crustly/logs/, detailed logging
    let _guard = logging::setup_from_cli(cli_args.debug)
        .map_err(|e| anyhow::anyhow!("Failed to initialize logging: {}", e))?;

    // Clean up old log files (keep last 7 days)
    if cli_args.debug {
        if let Ok(removed) = logging::cleanup_old_logs(7) {
            if removed > 0 {
                tracing::info!("🧹 Cleaned up {} old log file(s)", removed);
            }
        }
    }

    // Run CLI application
    cli::run().await
}

//! TUI Runner
//!
//! Main event loop and terminal setup for the TUI.

use super::app::App;
use super::events::{EventHandler, TuiEvent};
use super::render;
use super::theme::Theme;
use anyhow::Result;
use crossterm::{
    event::{
        DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    style::Print,
    terminal::{
        disable_raw_mode, enable_raw_mode, supports_keyboard_enhancement, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use ratatui_image::picker::Picker;
use std::io;

/// Some terminals turn the mouse wheel into arrow keys on the alternate
/// screen, which would browse the input history.
const WHEEL_IS_NOT_ARROWS: &str = "\x1b[?1007l";
const WHEEL_IS_ARROWS: &str = "\x1b[?1007h";

/// Run the TUI application
pub async fn run(mut app: App) -> Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        EnableBracketedPaste,
        Print(WHEEL_IS_NOT_ARROWS)
    )?;

    // Query whether the terminal supports the Kitty keyboard protocol
    // (needed to disambiguate Shift+Enter from plain Enter). Must run after
    // raw mode is enabled since it reads a synchronous response from stdin.
    // Run on a blocking-pool thread with an explicit timeout: on a
    // terminal/multiplexer that never answers the query, this must not
    // hang startup or block the async runtime thread indefinitely.
    let (answers, kitty_keyboard_supported) = match tokio::time::timeout(
        std::time::Duration::from_millis(1000),
        tokio::task::spawn_blocking(supports_keyboard_enhancement),
    )
    .await
    {
        Ok(Ok(Ok(supported))) => (true, supported),
        _ => (false, false),
    };
    if kitty_keyboard_supported {
        // Fall back to no keyboard enhancement on failure rather than
        // propagating the error - bailing out here would leave the
        // terminal in raw/alternate-screen mode with no cleanup.
        if let Err(e) = execute!(
            stdout,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        ) {
            tracing::warn!("Failed to enable Kitty keyboard protocol: {e}");
        }
    }
    app.set_kitty_keyboard_protocol_active(kitty_keyboard_supported);
    app.theme = Theme::detect(app.ui());
    prepare_image_preview(&mut app, answers).await;

    // Run everything else and capture the result instead of using `?`, so
    // the terminal is always restored below regardless of whether setup
    // (Terminal::new, app.initialize()) or the main loop itself fails.
    let result = run_inner(stdout, &mut app).await;

    // Restore terminal unconditionally.
    if kitty_keyboard_supported {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        LeaveAlternateScreen,
        DisableBracketedPaste,
        DisableMouseCapture,
        Print(WHEEL_IS_ARROWS),
        crossterm::cursor::Show
    );

    app.discard_pending();
    // The session ends here: what it taught is saved before exit.
    if result.is_ok() {
        app.finish_memory().await;
    }

    result
}

/// Ask the terminal how it draws images, for the attachments view. Must come
/// after the keyboard query and before the input listener: all three read
/// stdin. A terminal that did not answer the first question is not asked
/// another; it gets half-blocks.
async fn prepare_image_preview(app: &mut App, terminal_answers: bool) {
    if !app.wants_image_preview() {
        return;
    }
    let (picker, typed) = if terminal_answers {
        tokio::task::spawn_blocking(super::terminal_images::query)
            .await
            .unwrap_or_else(|_| (Picker::halfblocks(), Vec::new()))
    } else {
        (Picker::halfblocks(), Vec::new())
    };
    tracing::debug!("Image previews use {:?}", picker.protocol_type());
    app.set_image_picker(picker);
    let events = app.event_sender();
    for key in typed {
        let _ = events.send(TuiEvent::Key(key));
    }
}

/// Create the terminal, initialize the app, and run the main loop. Split out
/// from `run()` so terminal state can always be restored by the caller
/// regardless of whether this succeeds or fails partway through.
async fn run_inner(stdout: io::Stdout, app: &mut App) -> Result<()> {
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    app.initialize().await?;

    let event_sender = app.event_sender();
    EventHandler::start_terminal_listener(event_sender);

    run_loop(&mut terminal, app).await
}

/// Main event loop
async fn run_loop<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()>
where
    <B as Backend>::Error: std::error::Error + Send + Sync + 'static,
{
    let mut mouse = false;
    loop {
        if app.ui().mouse != mouse {
            mouse = !mouse;
            let done = if mouse {
                execute!(io::stdout(), EnableMouseCapture)
            } else {
                execute!(io::stdout(), DisableMouseCapture)
            };
            if let Err(e) = done {
                tracing::warn!("Failed to switch the mouse wheel: {e}");
            }
        }

        // Render
        terminal.draw(|f| render::render(f, app))?;

        // Check for quit
        if app.should_quit {
            break;
        }

        // Wait for next event with timeout
        let event =
            tokio::time::timeout(tokio::time::Duration::from_millis(100), app.next_event()).await;

        // Handle event if received
        if let Ok(Some(event)) = event {
            if let Err(e) = app.handle_event(event).await {
                // Show error in UI
                app.tell_error(e.to_string());
            }

            // Drain whatever else is already queued before repainting. The loop
            // renders once per iteration, so handling one event per iteration
            // meant a full-screen redraw per keystroke: a paste that arrives as
            // one key event per character (any terminal without bracketed paste)
            // repainted once per character and crawled.
            //
            // Bounded so a saturated queue - streaming tokens, say - cannot
            // starve rendering completely.
            const MAX_EVENTS_PER_FRAME: usize = 256;
            for _ in 0..MAX_EVENTS_PER_FRAME {
                let Some(queued) = app.try_next_event() else {
                    break;
                };
                if let Err(e) = app.handle_event(queued).await {
                    app.tell_error(e.to_string());
                }
                if app.should_quit {
                    break;
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::llm::agent::AgentService;
    use crate::llm::provider::{
        LLMRequest, LLMResponse, Provider, ProviderStream, Result as ProviderResult,
    };
    use crate::services::ServiceContext;
    use async_trait::async_trait;
    use ratatui::backend::TestBackend;
    use std::sync::Arc;

    struct DummyProvider;

    #[async_trait]
    impl Provider for DummyProvider {
        async fn complete(&self, _request: LLMRequest) -> ProviderResult<LLMResponse> {
            unimplemented!("run_loop test never calls complete()")
        }
        async fn stream(&self, _request: LLMRequest) -> ProviderResult<ProviderStream> {
            unimplemented!("run_loop test never calls stream()")
        }
        fn name(&self) -> &str {
            "dummy"
        }
        fn default_model(&self) -> &str {
            "dummy-model"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["dummy-model".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(4096)
        }
        fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
            0.0
        }
    }

    #[tokio::test]
    async fn run_loop_exits_immediately_when_should_quit_is_set() {
        let db = Database::connect_in_memory().await.expect("in-memory db");
        db.run_migrations().await.expect("run migrations");
        let context = ServiceContext::new(db.pool().clone());
        let agent_service = Arc::new(AgentService::new(Arc::new(DummyProvider), context.clone()));
        let mut app = App::new(agent_service, context);
        app.should_quit = true;

        let backend = TestBackend::new(20, 10);
        let mut terminal = Terminal::new(backend).expect("create terminal");

        run_loop(&mut terminal, &mut app)
            .await
            .expect("run_loop should exit cleanly once should_quit is set");
    }
}

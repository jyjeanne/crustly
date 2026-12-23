//! The row above the input: Ferris and what Crustly is doing.

use crate::tui::app::{App, Ended};
use crate::tui::components::ferris::{self, Mood};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};
use std::time::Duration;

/// `95s` -> `"1m 35s"`, `12s` -> `"12s"`.
pub(super) fn format_elapsed(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

/// The mood and the words for it, which always say the same thing. None once
/// there is nothing to say.
fn state(app: &App) -> Option<(Mood, String)> {
    if !app.approvals.is_empty() {
        return Some((Mood::Asking, "waiting for your permission".to_string()));
    }
    if app.is_processing {
        let writes = app.live_reply.as_ref().is_some_and(|r| !r.is_blank());
        let what = if writes { "writing" } else { "thinking" };
        let time = format_elapsed(app.processing_elapsed().unwrap_or_default());
        return Some((Mood::Working, format!("{what}  {time} · Esc interrupts")));
    }
    let (ended, time) = app.ended()?;
    let time = format_elapsed(time);
    Some(match ended {
        Ended::Done => (Mood::Happy, format!("done in {time}")),
        Ended::Failed => (Mood::Sad, format!("failed after {time}")),
        Ended::Stopped => (Mood::Sad, format!("stopped after {time}")),
    })
}

pub(super) fn render_activity(f: &mut Frame, app: &App, area: Rect) {
    let Some((mood, says)) = state(app).filter(|_| area.height > 0) else {
        return;
    };
    let line = Line::from(vec![
        Span::raw(" "),
        ferris::mini(app.animation_frame, mood),
        Span::styled(format!("  {says}"), app.theme.muted()),
    ]);
    f.buffer_mut().set_line(area.x, area.y, &line, area.width);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_time_reads_naturally() {
        assert_eq!(format_elapsed(Duration::from_secs(12)), "12s");
        assert_eq!(format_elapsed(Duration::from_secs(95)), "1m 35s");
    }
}

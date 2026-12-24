//! Ferris, Rust's crab mascot, drawn in half blocks.
//!
//! Every frame is a pure function of the app's animation tick (one every
//! 100ms), so the art needs no state of its own. Pass a constant tick to
//! freeze it (`[ui] animations = false`).

use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

/// Ferris's red. For the drawing only: text about errors uses `danger`.
pub const SHELL: Color = Color::Rgb(226, 58, 42);
const SHADE: Color = Color::Rgb(158, 34, 26);
const EYE: Color = Color::Rgb(250, 250, 250);
const PUPIL: Color = Color::Rgb(20, 20, 26);

/// Columns every frame takes; rows are padded to it so Ferris never jitters.
pub const WIDTH: usize = 17;
/// Terminal rows every frame takes: two pixels each.
pub const HEIGHT: usize = 4;

/// What Ferris is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    /// Waiting for a message.
    Idle,
    /// The model works.
    Working,
    /// The user must answer.
    Asking,
    /// Just finished.
    Happy,
    /// Just failed.
    Sad,
}

type Pixels = [&'static str; HEIGHT * 2];

// s: shell, d: shade, w: white of the eye, k: pupil, any other: nothing.
const CLAWS_UP: Pixels = [
    "s.s..ss...ss..s.s",
    "sss.swks.skws.sss",
    ".s..swws.swws..s.",
    ".ss.sssssssss.ss.",
    "..sssssssssssss..",
    "...sssdddddsss...",
    "...sssssssssss...",
    "..s..s.....s..s..",
];
const CLAWS_DOWN: Pixels = [
    ".....ss...ss.....",
    "....swks.skws....",
    "s.s.swws.swws.s.s",
    "sss.sssssssss.sss",
    ".sssssssssssssss.",
    "...sssdddddsss...",
    "...sssssssssss...",
    "...s..s...s..s...",
];
const BLINK: Pixels = [
    "s.s..ss...ss..s.s",
    "sss.ssss.ssss.sss",
    ".s..sdds.sdds..s.",
    ".ss.sssssssss.ss.",
    "..sssssssssssss..",
    "...sssdddddsss...",
    "...sssssssssss...",
    "..s..s.....s..s..",
];
const SAD: Pixels = [
    ".................",
    ".....ss...ss.....",
    "....sdds.sdds....",
    "s.s.sssssssss.s.s",
    "sssssssssssssssss",
    "...ssssdddssss...",
    "...ssdsssssdss...",
    "...s..s...s..s...",
];

fn pixels(tick: usize, mood: Mood) -> &'static Pixels {
    match mood {
        Mood::Sad => &SAD,
        Mood::Asking => &CLAWS_UP,
        Mood::Happy if (tick / 2).is_multiple_of(2) => &CLAWS_UP,
        Mood::Happy => &CLAWS_DOWN,
        _ if tick % 30 < 2 => &BLINK,
        Mood::Working if (tick / 3).is_multiple_of(2) => &CLAWS_UP,
        Mood::Idle if (tick / 6).is_multiple_of(2) => &CLAWS_UP,
        _ => &CLAWS_DOWN,
    }
}

fn color(pixel: u8) -> Option<Color> {
    match pixel {
        b's' => Some(SHELL),
        b'd' => Some(SHADE),
        b'w' => Some(EYE),
        b'k' => Some(PUPIL),
        _ => None,
    }
}

/// Ferris at `tick`: [`HEIGHT`] lines of [`WIDTH`] columns.
pub fn sprite(tick: usize, mood: Mood) -> Vec<Line<'static>> {
    pixels(tick, mood)
        .chunks(2)
        .map(|rows| {
            let cells = rows[0].bytes().zip(rows[1].bytes());
            Line::from_iter(
                cells.map(|(top, bottom)| match (color(top), color(bottom)) {
                    (None, None) => Span::raw(" "),
                    (Some(t), None) => Span::styled("▀", Style::new().fg(t)),
                    (None, Some(b)) => Span::styled("▄", Style::new().fg(b)),
                    (Some(t), Some(b)) => Span::styled("▀", Style::new().fg(t).bg(b)),
                }),
            )
        })
        .collect()
}

/// How far from the left of a `lane` columns wide Ferris stands at `tick`:
/// it walks to the right edge and back, one column every two ticks.
pub fn lane_offset(tick: usize, lane: usize) -> usize {
    let travel = lane.saturating_sub(WIDTH);
    if travel == 0 {
        return 0;
    }
    let position = (tick / 2) % (2 * travel);
    position.min(2 * travel - position)
}

/// Ferris walking in a lane, as lines that are all exactly `lane` columns.
/// Empty when the lane is too narrow for it.
pub fn walking_lines(tick: usize, lane: usize, mood: Mood) -> Vec<Line<'static>> {
    if lane < WIDTH {
        return Vec::new();
    }
    let left = lane_offset(tick, lane);
    let right = lane - WIDTH - left;
    sprite(tick, mood)
        .into_iter()
        .map(|mut line| {
            line.spans.insert(0, Span::raw(" ".repeat(left)));
            line.spans.push(Span::raw(" ".repeat(right)));
            line
        })
        .collect()
}

/// Ferris in one row of 7 columns, in ASCII, in place of the spinner.
pub fn mini(tick: usize, mood: Mood) -> Span<'static> {
    let art = match mood {
        Mood::Sad => "v(x x)v",
        Mood::Asking => "V(o o)V",
        Mood::Happy => "\\(^ ^)/",
        _ if tick % 30 < 2 => "V(- -)V",
        _ if (tick / 3).is_multiple_of(2) => "V(o o)v",
        _ => "v(o o)V",
    };
    Span::styled(art, Style::new().fg(SHELL).add_modifier(Modifier::BOLD))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOODS: [Mood; 5] = [
        Mood::Idle,
        Mood::Working,
        Mood::Asking,
        Mood::Happy,
        Mood::Sad,
    ];

    #[test]
    fn every_frame_has_the_same_size() {
        for tick in 0..200 {
            for mood in MOODS {
                let lines = sprite(tick, mood);
                assert_eq!(lines.len(), HEIGHT);
                assert!(lines.iter().all(|l| l.width() == WIDTH), "{tick} {mood:?}");
                assert_eq!(mini(tick, mood).width(), 7);
            }
        }
    }

    #[test]
    fn ferris_stays_in_its_lane() {
        for lane in 0..60 {
            for tick in 0..300 {
                let lines = walking_lines(tick, lane, Mood::Working);
                assert_eq!(lines.is_empty(), lane < WIDTH);
                assert!(lines.iter().all(|l| l.width() == lane));
            }
        }
    }
}

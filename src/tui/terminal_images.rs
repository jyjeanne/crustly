//! How this terminal draws images, asked once at startup.
//!
//! `ratatui_image` can ask by itself, but it throws away the keys typed while
//! it waits. Here they are kept and replayed.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui_image::picker::Picker;

/// Ask the terminal, for a second at most. Returns the picker, with
/// half-blocks when there is no answer, and the keys typed meanwhile. Blocks;
/// nothing else may read the terminal's input during that time.
#[cfg(unix)]
pub fn query() -> (Picker, Vec<KeyEvent>) {
    use std::io::IsTerminal;
    let (input, output) = (std::io::stdin(), std::io::stdout());
    if !input.is_terminal() || !output.is_terminal() {
        return (Picker::halfblocks(), Vec::new());
    }
    unix::ask(
        &input,
        &mut output.lock(),
        std::time::Duration::from_secs(1),
    )
}

/// The console gives no way to read an answer without taking the keys typed
/// with it, so half-blocks.
#[cfg(not(unix))]
pub fn query() -> (Picker, Vec<KeyEvent>) {
    (Picker::halfblocks(), Vec::new())
}

/// What a terminal sent: its answers, and keys.
#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Answer(&'a [u8]),
    Key(KeyEvent),
}

/// Split what a terminal sent into its answers and the keys typed.
#[cfg_attr(not(unix), allow(dead_code))]
fn split(mut bytes: &[u8]) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    while !bytes.is_empty() {
        let (piece, length) = next_piece(bytes);
        pieces.extend(piece);
        bytes = &bytes[length..];
    }
    pieces
}

fn next_piece(bytes: &[u8]) -> (Option<Piece<'_>>, usize) {
    const ESC: u8 = 0x1b;
    let key = |code, modifiers| Some(Piece::Key(KeyEvent::new(code, modifiers)));
    let none = KeyModifiers::NONE;
    match bytes {
        [ESC, b'[', rest @ ..] => {
            let Some(end) = rest.iter().position(|b| (0x40..=0x7e).contains(b)) else {
                // Cut short: half an answer.
                return (None, bytes.len());
            };
            let length = end + 3;
            let parameters = std::str::from_utf8(&rest[..end]).unwrap_or_default();
            let piece = match rest[end] {
                b'A' => key(KeyCode::Up, none),
                b'B' => key(KeyCode::Down, none),
                b'C' => key(KeyCode::Right, none),
                b'D' => key(KeyCode::Left, none),
                b'u' if !parameters.starts_with('?') => enhanced_key(parameters).map(Piece::Key),
                _ => Some(Piece::Answer(&bytes[..length])),
            };
            (piece, length)
        }
        // A string: up to ESC \ or BEL.
        [ESC, b'_' | b'P' | b']' | b'^' | b'X', ..] => {
            let end = (2..bytes.len())
                .find(|&i| bytes[i] == 7 || (bytes[i] == b'\\' && bytes[i - 1] == ESC));
            let length = end.map_or(bytes.len(), |i| i + 1);
            (Some(Piece::Answer(&bytes[..length])), length)
        }
        [ESC, ..] => (key(KeyCode::Esc, none), 1),
        [b'\r' | b'\n', ..] => (key(KeyCode::Enter, none), 1),
        [b'\t', ..] => (key(KeyCode::Tab, none), 1),
        [8 | 0x7f, ..] => (key(KeyCode::Backspace, none), 1),
        [control @ 1..=26, ..] => (
            key(
                KeyCode::Char(char::from(control - 1 + b'a')),
                KeyModifiers::CONTROL,
            ),
            1,
        ),
        _ => {
            let length = (1..=bytes.len().min(4))
                .find(|&n| std::str::from_utf8(&bytes[..n]).is_ok())
                .unwrap_or(1);
            let typed = std::str::from_utf8(&bytes[..length]).ok();
            let typed = typed
                .and_then(|text| text.chars().next())
                .filter(|c| !c.is_control());
            (typed.and_then(|c| key(KeyCode::Char(c), none)), length)
        }
    }
}

/// `code;modifiers` of the Kitty keyboard protocol, which is on by then.
fn enhanced_key(parameters: &str) -> Option<KeyEvent> {
    let mut parts = parameters.split(';');
    let number = |part: Option<&str>| part?.split(':').next()?.parse::<u32>().ok();
    let code = match char::from_u32(number(parts.next())?)? {
        '\x1b' => KeyCode::Esc,
        '\r' => KeyCode::Enter,
        '\t' => KeyCode::Tab,
        '\x7f' => KeyCode::Backspace,
        c if c.is_control() => return None,
        c => KeyCode::Char(c),
    };
    // Shift, Alt and Control have the same bits in both.
    let bits = number(parts.next()).unwrap_or(1).saturating_sub(1);
    let modifiers = [
        (1, KeyModifiers::SHIFT),
        (2, KeyModifiers::ALT),
        (4, KeyModifiers::CONTROL),
    ]
    .into_iter()
    .filter(|(bit, _)| bits & bit != 0)
    .fold(KeyModifiers::NONE, |all, (_, modifier)| all | modifier);
    Some(KeyEvent::new(code, modifiers))
}

#[cfg(unix)]
mod unix {
    use super::{split, Piece};
    use crossterm::event::KeyEvent;
    use ratatui_image::picker::cap_parser::{Parser, QueryStdioOptions, Response};
    use ratatui_image::picker::{Picker, ProtocolType};
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    use std::io::Write;
    use std::os::fd::AsFd;
    use std::time::{Duration, Instant};

    /// Terminals that answer but draw one of these protocols wrongly.
    fn unusable() -> Vec<ProtocolType> {
        let set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
        if set("WEZTERM_EXECUTABLE") || set("KONSOLE_VERSION") {
            vec![ProtocolType::Kitty, ProtocolType::Sixel]
        } else {
            Vec::new()
        }
    }

    pub(super) fn ask(
        input: &impl AsFd,
        output: &mut impl Write,
        timeout: Duration,
    ) -> (Picker, Vec<KeyEvent>) {
        let fallback = Picker::halfblocks();
        let options = QueryStdioOptions {
            blacklist_protocols: unusable(),
            ..Default::default()
        };
        let query = Parser::query(fallback.tmux_detected(), options);
        if output
            .write_all(query.as_bytes())
            .and_then(|()| output.flush())
            .is_err()
        {
            return (fallback, Vec::new());
        }

        let deadline = Instant::now() + timeout;
        let mut sent = Vec::new();
        let (mut answers, mut complete) = (Vec::new(), false);
        while !complete && read_some(input, deadline, &mut sent) {
            (answers, complete) = parse(&sent);
        }
        let keys = split(&sent)
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Key(key) => Some(key),
                Piece::Answer(_) => None,
            })
            .collect();
        (picker(&answers).unwrap_or(fallback), keys)
    }

    /// The answers in `sent`, and whether the last one, the status every
    /// terminal reports, is there.
    fn parse(sent: &[u8]) -> (Vec<Response>, bool) {
        let mut parser = Parser::new();
        let mut answers = Vec::new();
        for piece in split(sent) {
            if let Piece::Answer(bytes) = piece {
                for byte in bytes {
                    answers.extend(parser.push(char::from(*byte)));
                }
            }
        }
        let complete = answers.contains(&Response::Status);
        (answers, complete)
    }

    /// Append what arrives before `deadline`. False when nothing does.
    fn read_some(input: &impl AsFd, deadline: Instant, sent: &mut Vec<u8>) -> bool {
        let left = deadline.saturating_duration_since(Instant::now());
        let Ok(left) = Timespec::try_from(left) else {
            return false;
        };
        let mut ready = [PollFd::new(input, PollFlags::IN)];
        if !matches!(poll(&mut ready, Some(&left)), Ok(1..))
            || !ready[0].revents().contains(PollFlags::IN)
        {
            return false;
        }
        let mut buffer = [0; 256];
        match rustix::io::read(input, &mut buffer) {
            Ok(count) if count > 0 => {
                sent.extend_from_slice(&buffer[..count]);
                true
            }
            _ => false,
        }
    }

    /// The picker for these answers. Without the size of a cell, only
    /// half-blocks work.
    fn picker(answers: &[Response]) -> Option<Picker> {
        let size = answers.iter().find_map(|answer| match answer {
            Response::CellSize(size) => size.filter(|(w, h)| *w > 0 && *h > 0),
            _ => None,
        })?;
        // Also looks at the variables by which iTerm2 is recognised.
        #[allow(deprecated)]
        let mut picker = Picker::from_fontsize(size.into());
        if answers.contains(&Response::Kitty) {
            picker.set_protocol_type(ProtocolType::Kitty);
        } else if answers.contains(&Response::Sixel) {
            picker.set_protocol_type(ProtocolType::Sixel);
        }
        Some(picker)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crossterm::event::{KeyCode, KeyModifiers};

        fn asked(terminal: &'static [u8], timeout: u64) -> (Picker, String, Duration) {
            let (input, mut typed) = std::io::pipe().unwrap();
            typed.write_all(terminal).unwrap();
            let mut question = Vec::new();
            let start = Instant::now();
            // `typed` stays open: the terminal is there, and silent.
            let (picker, keys) = ask(&input, &mut question, Duration::from_millis(timeout));
            assert!(question.ends_with(b"\x1b[5n"), "{question:?}");
            let keys = keys
                .into_iter()
                .map(|key| match (key.code, key.modifiers) {
                    (KeyCode::Char(c), KeyModifiers::NONE) => c.to_string(),
                    (code, modifiers) => format!("<{modifiers:?} {code:?}>"),
                })
                .collect();
            (picker, keys, start.elapsed())
        }

        /// AT-30.
        #[test]
        fn a_silent_terminal_gets_half_blocks_and_loses_no_key() {
            let (picker, keys, took) = asked("why é?".as_bytes(), 100);
            assert_eq!(picker.protocol_type(), ProtocolType::Halfblocks);
            assert_eq!(keys, "why é?");
            assert!(took < Duration::from_secs(5), "{took:?}");
        }

        #[test]
        fn answers_and_keys_are_told_apart() {
            let (picker, keys, took) = asked(
                b"a\x1b_Gi=31;OK\x1b\\b\x1b[?62;4c\x1b[6;20;10t\x1b[99;5uc\x1b[0nd",
                60_000,
            );
            assert_eq!(picker.protocol_type(), ProtocolType::Kitty);
            let size = picker.font_size();
            assert_eq!((size.width, size.height), (10, 20));
            assert_eq!(keys, "ab<KeyModifiers(CONTROL) Char('c')>cd");
            assert!(took < Duration::from_secs(30), "stops at the status");
        }

        #[test]
        fn a_terminal_without_graphics() {
            let (picker, keys, _) = asked(b"\x1b[?1;2c\x1b[0n", 60_000);
            assert_eq!(picker.protocol_type(), ProtocolType::Halfblocks);
            assert_eq!(keys, "");
        }
    }
}

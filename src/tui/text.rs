//! Text made safe and cut to size for a terminal.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// `text` with everything a terminal would drop, reorder or act on written
/// out: the text comes from a model, and what is approved is what is read.
pub fn visible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push('\n'),
            '\t' => out.push_str("    "),
            c if hides(c) => out.extend(c.escape_unicode()),
            c => out.push(c),
        }
    }
    out
}

/// Whether [`visible`] would change `text`: it cannot be shown as it is.
pub fn hidden(text: &str) -> bool {
    text.chars().any(|c| c == '\n' || c == '\t' || hides(c))
}

fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c,
            // Soft hyphen, fillers, zero-width, bidirectional marks,
            // separators, invisible operators.
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
            | '\u{fff9}'..='\u{fffb}'
            // Tags and variation selectors, which can carry hidden text.
            | '\u{e0000}'..='\u{e0fff}')
}

/// `text` in rows of at most `width` columns, with nothing left out.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    for line in visible(text).split('\n') {
        let mut row = String::new();
        let mut used = 0;
        for c in line.chars() {
            let columns = c.width().unwrap_or(0);
            if used + columns > width && !row.is_empty() {
                rows.push(std::mem::take(&mut row));
                used = 0;
            }
            row.push(c);
            used += columns;
        }
        rows.push(row);
    }
    rows
}

/// `text` as one row of at most `width` columns.
pub fn cut(text: &str, width: usize) -> String {
    let flat = visible(&text.replace('\n', " "));
    let mut rows = wrap(&flat, width);
    if rows.len() <= 1 {
        return flat;
    }
    let mut row = wrap(&flat, width.saturating_sub(1)).swap_remove(0);
    rows.clear();
    row.push('…');
    row
}

/// The end of `text` in at most `width` columns: it says the most of a path.
pub fn cut_start(text: &str, width: usize) -> String {
    let flat = visible(&text.replace('\n', " "));
    if flat.width() <= width {
        return flat;
    }
    let mut used = 1;
    let kept = flat.char_indices().rev().take_while(|(_, c)| {
        used += c.width().unwrap_or(0);
        used <= width
    });
    let from = kept.last().map_or(flat.len(), |(at, _)| at);
    format!("…{}", &flat[from..])
}

/// `text` in exactly `width` columns, cut or padded.
pub fn fit(text: &str, width: usize) -> String {
    let mut row = cut(text, width);
    row.extend(std::iter::repeat_n(' ', width.saturating_sub(row.width())));
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_terminal_would_hide_is_written_out() {
        assert_eq!(
            visible("rm \u{202e}cod\u{200b} \x1b[2K\r"),
            "rm \\u{202e}cod\\u{200b} \\u{1b}[2K\\u{d}"
        );
        assert_eq!(visible("é 漢字 🦀 a\tb"), "é 漢字 🦀 a    b");
        assert_eq!(visible("a\u{e0041}\u{3164}"), "a\\u{e0041}\\u{3164}");
    }

    #[test]
    fn wrapping_loses_nothing_and_counts_columns() {
        let text = "cargo   test 漢字漢字 --all";
        for width in 2..40 {
            let rows = wrap(text, width);
            assert_eq!(rows.concat(), text);
            for row in &rows {
                let columns: usize = row.chars().filter_map(UnicodeWidthChar::width).sum();
                assert!(columns <= width, "{width}: {row:?}");
            }
        }
        assert_eq!(wrap("a\n\nb", 10), ["a", "", "b"]);
    }

    #[test]
    fn a_cut_says_so() {
        assert_eq!(cut("short", 10), "short");
        assert_eq!(cut("two\nlines", 20), "two lines");
        assert_eq!(cut("much too long", 6), "much …");
    }

    #[test]
    fn a_column_is_as_wide_as_asked() {
        for text in ["", "short", "漢字漢字漢字", "much too long for it"] {
            assert_eq!(fit(text, 8).width(), 8, "{text}");
        }
    }
}

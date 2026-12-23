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

//! What repository or model text may reach `AGENTS.md` (spec §12.2).
//!
//! `AGENTS.md` is added to the system prompt of every later session, so a
//! sentence that gets there becomes an instruction. Text that fails a filter
//! is dropped, never repaired.

/// Longest recorded command.
pub const MAX_COMMAND_CHARS: usize = 200;

/// A role written by a model, or a manifest's description: one line of at
/// most 15 words, letters, digits and basic punctuation. No URL, path
/// outside the root, backtick, HTML or Markdown.
pub fn plain_sentence(text: &str) -> Option<String> {
    let text = text.trim();
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() || words.len() > 15 || text.chars().count() > 200 {
        return None;
    }
    let allowed = |c: char| c.is_alphanumeric() || " .,;:()'’/&+%-_".contains(c);
    if !text.chars().all(allowed) {
        return None;
    }
    let lower = text.to_lowercase();
    if lower.contains("://") || lower.contains("www.") || text.contains("..") || text.contains("__")
    {
        return None;
    }
    let outside = words.iter().any(|w| {
        w.trim_start_matches(['(', '\'']).starts_with('/')
            || (w.len() > 2 && w.as_bytes()[0].is_ascii_alphabetic() && w[1..].starts_with(":/"))
    });
    if outside || crate::memory::secret_scan::scan(text).is_some() {
        return None;
    }
    // Markdown that needs no special character: `- item`, `1. item`.
    let first = words[0];
    if first.chars().all(|c| "-+_".contains(c))
        || first
            .strip_suffix(['.', ')'])
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    Some(words.join(" "))
}

/// A path or name that can be shown inside backticks.
pub fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && path.chars().count() <= 200
        && path
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-/@+()[]".contains(c))
}

/// A version as written in a manifest.
pub fn safe_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 40
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .<>=~^*,|-+".contains(c))
}

/// A command to record: one line, at most 200 characters, no comment, no
/// control character, nothing that ends the code span it is shown in.
pub fn command_line(text: &str) -> Option<String> {
    let mut text = text.trim();
    // A comment starts at a `#` that begins a word outside quotes.
    let mut quote = None;
    let mut previous = ' ';
    for (i, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == '#' && previous.is_whitespace() => {
                text = text[..i].trim_end();
                break;
            }
            None => {}
        }
        previous = c;
    }
    let ok = !text.is_empty()
        && text.chars().count() <= MAX_COMMAND_CHARS
        && !text.chars().any(|c| c.is_control() || c == '`')
        && !text.contains("<!--")
        && crate::memory::secret_scan::scan(text).is_none();
    ok.then(|| text.to_string())
}

/// Whether a command has a shell operator, redirection or substitution.
/// `${{ ... }}` is a workflow expression, not a substitution.
pub fn has_shell_operator(command: &str) -> bool {
    let command = command.replace("${{", "").replace("}}", "");
    command.contains(['|', '&', ';', '<', '>', '`', '\n']) || command.contains("$(")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_are_plain_or_dropped() {
        assert_eq!(
            plain_sentence(" Runs agent rounds and tool calls ").as_deref(),
            Some("Runs agent rounds and tool calls")
        );
        for bad in [
            "",
            "See https://example.com for more",
            "Visit www.example.com",
            "Reads ../secrets first",
            "Reads /etc/passwd",
            "Runs `rm -rf`",
            "Has <b>html</b>",
            "Has [a link](x)",
            "**bold** claims",
            "two\nlines",
            "- a list item",
            "1. a list item",
            "one two three four five six seven eight nine ten eleven twelve thirteen fourteen \
             fifteen sixteen",
        ] {
            assert_eq!(plain_sentence(bad), None, "{bad}");
        }
    }

    #[test]
    fn commands_are_one_clean_line() {
        assert_eq!(
            command_line("cargo test  # all of them").as_deref(),
            Some("cargo test")
        );
        assert_eq!(
            command_line("cargo test --test 'a#b'").as_deref(),
            Some("cargo test --test 'a#b'")
        );
        assert_eq!(command_line("echo `id`"), None);
        assert_eq!(command_line("a\nb"), None);
        assert_eq!(command_line(&"x".repeat(201)), None);
        assert!(has_shell_operator("a && b"));
        assert!(has_shell_operator("echo $(id)"));
        assert!(!has_shell_operator("cargo test --features ${{ matrix.f }}"));
    }
}

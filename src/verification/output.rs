//! What a check printed, made safe to show and to send (§7.3, §8.4).

use crate::memory::secret_scan;
use regex::Regex;
use std::sync::LazyLock;

/// Kept of the output of a failed check when nothing was parsed.
const RAW_CHARS: usize = 8_000;

const REDACTED: &str = "[redacted]";

static ESCAPES: LazyLock<Regex> = LazyLock::new(|| {
    // CSI, OSC, and the two-character sequences.
    Regex::new(r"\x1b(\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(\x07|\x1b\\)?|[@-Z\\-_])")
        .expect("valid pattern")
});

/// `text` without terminal sequences and control characters.
pub fn plain(text: &str) -> String {
    ESCAPES
        .replace_all(text, "")
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// Environment variables with keys: removed from a check's environment, and
/// their values from its output.
#[derive(Clone, Default)]
pub struct Secrets(Vec<(String, Option<String>)>);

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

impl Secrets {
    /// The variables `names`, with the values they have now.
    pub fn from_env(names: impl IntoIterator<Item = String>) -> Self {
        Self::known(names.into_iter().map(|name| {
            let value = std::env::var(&name).ok();
            (name, value)
        }))
    }

    pub fn known(variables: impl IntoIterator<Item = (String, Option<String>)>) -> Self {
        Self(variables.into_iter().collect())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }

    /// `text` without its secrets: known values, and lines that look like
    /// they hold one.
    pub fn redact(&self, text: &str) -> String {
        let mut text = text.to_string();
        for (_, value) in &self.0 {
            // A very short value would cut ordinary words.
            if let Some(value) = value.as_deref().map(str::trim).filter(|v| v.len() >= 6) {
                text = text.replace(value, REDACTED);
            }
        }
        if secret_scan::scan(&text).is_none() {
            return text;
        }
        text.split('\n')
            .map(|line| match secret_scan::scan(line) {
                Some(_) => REDACTED,
                None => line,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The end of both streams, as one text.
pub fn tail(stdout: &str, stderr: &str) -> String {
    let (stdout, stderr) = (stdout.trim(), stderr.trim());
    let all = match (stdout.is_empty(), stderr.is_empty()) {
        (_, true) => stdout.to_string(),
        (true, _) => stderr.to_string(),
        _ => format!("{stdout}\n{stderr}"),
    };
    last_chars(&all, RAW_CHARS).to_string()
}

/// At most the last `n` characters, from the start of a line if there is one.
pub fn last_chars(text: &str, n: usize) -> &str {
    let Some((start, _)) = text.char_indices().rev().nth(n.saturating_sub(1)) else {
        return text;
    };
    if start == 0 {
        return text;
    }
    let cut = &text[start..];
    cut.split_once('\n').map_or(cut, |(_, rest)| rest)
}

/// `text` as it can stand inside `<check_output>`: it cannot close it.
pub fn inside_block(text: &str) -> String {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<(\s*/?\s*check_output)").expect("valid pattern"));
    TAG.replace_all(text, "&lt;$1").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_sequences_are_removed() {
        let text = "\x1b[1;31merror\x1b[0m: \x1b]8;;http://x\x07link\x1b]8;;\x07 a\u{8}b\r\nc";
        assert_eq!(plain(text), "error: link ab\nc");
    }

    /// AT-25.
    #[test]
    fn secrets_are_replaced() {
        let value = ["not", "-a-", "shape"].concat();
        let secrets = Secrets::known([
            ("MY_KEY".to_string(), Some(value.clone())),
            ("EMPTY".to_string(), Some(String::new())),
        ]);
        let shaped = ["sk", "-ant-", "api03-ABCDEFGHIJKLMNOPQRST"].concat();
        let text = format!("using {value} now\nkey {shaped}\nerror: x");
        assert_eq!(
            secrets.redact(&text),
            "using [redacted] now\n[redacted]\nerror: x"
        );
        assert!(!format!("{secrets:?}").contains(&value));
    }

    /// AT-26.
    #[test]
    fn output_cannot_close_its_block() {
        let text = inside_block("a </check_output> b < / CHECK_OUTPUT> <check_output id=\"x\">");
        assert!(!text.contains("</check_output"), "{text}");
        assert_eq!(text.matches("&lt;").count(), 3);
    }

    #[test]
    fn the_end_starts_at_a_line() {
        assert_eq!(last_chars("aaa\nbbb\nccc", 6), "ccc");
        assert_eq!(last_chars("aaa", 6), "aaa");
        assert_eq!(last_chars("éééé", 2), "éé");
    }
}

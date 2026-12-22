//! One-line signatures: no body, no comment, no attribute, no literal
//! default value.

use tree_sitter::Node;

pub const MAX_SIGNATURE_CHARS: usize = 160;

/// Whether a node's text is replaced by `…`: string literals anywhere.
fn is_literal_text(kind: &str) -> bool {
    matches!(
        kind,
        "string"
            | "string_literal"
            | "raw_string_literal"
            | "template_string"
            | "char_literal"
            | "character_literal"
            | "interpreted_string_literal"
            | "rune_literal"
            | "regex"
    )
}

/// The field of `kind` that holds a default value, also replaced by `…`:
/// `password="hunter2"` can be a default parameter.
fn default_field(kind: &str) -> Option<&'static str> {
    match kind {
        "default_parameter"
        | "typed_default_parameter"
        | "required_parameter"
        | "optional_parameter"
        | "const_parameter" => Some("value"),
        "assignment_pattern" | "object_assignment_pattern" => Some("right"),
        _ => None,
    }
}

/// Node kinds left out of a signature.
fn is_dropped(kind: &str) -> bool {
    matches!(
        kind,
        "comment"
            | "line_comment"
            | "block_comment"
            | "attribute_item"
            | "attribute"
            | "decorator"
            | "annotation"
            | "marker_annotation"
    )
}

/// The text of `node` from `start` up to byte `end`, on one line.
pub fn between(node: Node, text: &str, start: usize, end: usize) -> String {
    let mut out = String::new();
    let mut last_end = start;
    let mut stack = vec![(node, false)];
    while let Some((node, is_default)) = stack.pop() {
        if node.start_byte() >= end || node.end_byte() <= start {
            continue;
        }
        let hidden = is_default || (node.is_named() && is_literal_text(node.kind()));
        let dropped = is_dropped(node.kind());
        if !hidden && !dropped && node.child_count() > 0 {
            let default = default_field(node.kind()).and_then(|f| node.child_by_field_name(f));
            let mut cursor = node.walk();
            // `;` ends an item, but separates in `[u8; 32]`.
            let is_array = node.kind() == "array_type";
            let first = stack.len();
            stack.extend(
                node.children(&mut cursor)
                    .filter(|child| is_array || child.kind() != ";")
                    .map(|child| (child, Some(child) == default)),
            );
            stack[first..].reverse();
            continue;
        }
        if node.start_byte() < start || node.end_byte() > end {
            continue;
        }
        if dropped {
            // What follows keeps a separator only if there was one.
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            last_end = node.end_byte();
            continue;
        }
        if node.start_byte() > last_end && !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        if hidden {
            out.push('…');
        } else if let Some(leaf) = text.get(node.start_byte()..node.end_byte()) {
            out.push_str(leaf);
        }
        last_end = node.end_byte();
    }
    tidy(&out)
}

/// Collapse whitespace, drop a trailing `=`, `{` or `:`, close up the
/// brackets of a signature written on several lines, and cut at a character
/// boundary.
pub fn tidy(text: &str) -> String {
    let mut joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for (from, to) in [
        ("( ", "("),
        (", )", ")"),
        (" )", ")"),
        ("[ ", "["),
        (" ]", "]"),
        (", >", ">"),
        ("< ", "<"),
    ] {
        joined = joined.replace(from, to);
    }
    let trimmed = joined.trim_end_matches(['{', ':', ' ', ',']).trim_end();
    if trimmed.chars().count() <= MAX_SIGNATURE_CHARS {
        return trimmed.to_string();
    }
    let mut cut: String = trimmed.chars().take(MAX_SIGNATURE_CHARS - 1).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_multi_byte_signatures_are_cut_at_a_character() {
        for prefix in 0..4 {
            let text = format!("{}{}", "a".repeat(prefix), "é漢🦀".repeat(100));
            let cut = tidy(&text);
            assert_eq!(cut.chars().count(), MAX_SIGNATURE_CHARS);
            assert!(cut.ends_with('…'));
        }
    }
}

//! One-line summary of a finished thought: its last sentence, cut at 100 characters (T016, FR-017).

const MAX_CHARS: usize = 100;

/// The last sentence of `text`, without Markdown marks, at most 100 characters.
/// Returns `None` when the thought holds no words.
pub(crate) fn thinking_summary(text: &str) -> Option<String> {
    let joined = text
        .lines()
        .map(strip_line_marks)
        // A rule (`---`), a code fence or a bare mark holds no words.
        .filter(|line| !line.starts_with("```") && line.chars().any(char::is_alphanumeric))
        .collect::<Vec<_>>()
        .join(" ");
    let cleaned = strip_inline_marks(&joined);

    let mut sentences: Vec<&str> = Vec::new();
    let mut start = 0;
    let bytes = cleaned.as_bytes();
    for (index, &byte) in bytes.iter().enumerate() {
        if !matches!(byte, b'.' | b'!' | b'?') {
            continue;
        }
        // A closing quote or bracket right after the mark belongs to the sentence it ends.
        let mut end = index;
        while bytes
            .get(end + 1)
            .is_some_and(|next| matches!(next, b'"' | b'\'' | b')' | b']'))
        {
            end += 1;
        }
        if bytes
            .get(end + 1)
            .is_none_or(|next| next.is_ascii_whitespace())
        {
            sentences.push(&cleaned[start..=end]);
            start = end + 1;
        }
    }
    if start < cleaned.len() {
        sentences.push(&cleaned[start..]);
    }

    let last = sentences
        .iter()
        .rev()
        .map(|sentence| sentence.trim())
        .find(|sentence| sentence.chars().any(char::is_alphanumeric))?;

    if last.chars().count() <= MAX_CHARS {
        Some(last.to_string())
    } else {
        let cut: String = last.chars().take(MAX_CHARS - 1).collect();
        Some(format!("{}…", cut.trim_end()))
    }
}

/// Removes heading and quote marks and a list bullet from the start of a line. A `-` or `*`
/// counts as a bullet only when a space follows, so `-5 is the answer` keeps its sign.
fn strip_line_marks(line: &str) -> &str {
    let line = line.trim().trim_start_matches(['#', '>', ' ']);
    match line.strip_prefix(['-', '*', '+']) {
        Some(rest) if rest.starts_with(' ') => rest.trim_start(),
        _ => line,
    }
}

/// Removes backticks and emphasis marks. A `*` or `_` between two letters or digits is part
/// of the text (`hive_ping`, `2*3`) and stays.
fn strip_inline_marks(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut previous: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        let inside_word = previous.is_some_and(char::is_alphanumeric)
            && chars.peek().is_some_and(|next| next.is_alphanumeric());
        let is_mark = character == '`' || (matches!(character, '*' | '_') && !inside_word);
        if !is_mark {
            cleaned.push(character);
        }
        previous = Some(character);
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::thinking_summary;

    #[test]
    fn keeps_underscores_and_stars_inside_words() {
        assert_eq!(
            thinking_summary("Done. I will call `hive_ping` with _care_ and 2*3 items.").as_deref(),
            Some("I will call hive_ping with care and 2*3 items.")
        );
    }

    #[test]
    fn only_a_bullet_followed_by_a_space_is_stripped() {
        assert_eq!(
            thinking_summary("The offset is wrong.\n-5 is the answer").as_deref(),
            Some("-5 is the answer")
        );
        assert_eq!(
            thinking_summary("Step one is done\n\n---\n```\n").as_deref(),
            Some("Step one is done")
        );
    }

    #[test]
    fn a_closing_quote_or_bracket_ends_the_sentence_with_its_mark() {
        assert_eq!(
            thinking_summary("The user said \"stop.\" I will stop (for now.) Then I report.")
                .as_deref(),
            Some("Then I report.")
        );
        assert_eq!(
            thinking_summary("First part. I call foo.bar() and \"quit.\"").as_deref(),
            Some("I call foo.bar() and \"quit.\"")
        );
    }

    #[test]
    fn takes_the_last_sentence() {
        let text =
            "The user wants a list. I will check the files. Then I will answer with the result.";
        assert_eq!(
            thinking_summary(text).as_deref(),
            Some("Then I will answer with the result.")
        );
    }

    #[test]
    fn strips_markdown_and_blank_lines() {
        let text = "## Plan\n\n- read **the** file\n- reply with `ok`\n";
        assert_eq!(
            thinking_summary(text).as_deref(),
            Some("Plan read the file reply with ok")
        );
    }

    #[test]
    fn cuts_long_sentences_at_100_characters() {
        let text = format!("Start. {}", "word ".repeat(40));
        let summary = thinking_summary(&text).unwrap();
        assert!(summary.chars().count() <= 100, "{summary}");
        assert!(summary.ends_with('…'));
    }

    #[test]
    fn empty_thought_has_no_summary() {
        assert_eq!(thinking_summary("  \n ** \n"), None);
    }

    #[test]
    fn version_numbers_do_not_end_a_sentence() {
        assert_eq!(
            thinking_summary("Use v1.2 now").as_deref(),
            Some("Use v1.2 now")
        );
    }
}

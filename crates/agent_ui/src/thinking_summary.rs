//! One-line summary of a finished thought: its last sentence, cut at 100 characters (T016, FR-017).

const MAX_CHARS: usize = 100;

/// The last sentence of `text`, without Markdown marks, at most 100 characters.
/// Returns `None` when the thought holds no words.
pub(crate) fn thinking_summary(text: &str) -> Option<String> {
    let cleaned: String = text
        .lines()
        .map(|line| line.trim().trim_start_matches(['#', '>', '-', '*', ' ']))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['*', '`', '_'], "");

    let mut sentences: Vec<&str> = Vec::new();
    let mut start = 0;
    let bytes = cleaned.as_bytes();
    for (index, &byte) in bytes.iter().enumerate() {
        let ends = matches!(byte, b'.' | b'!' | b'?')
            && bytes.get(index + 1).is_none_or(|next| *next == b' ');
        if ends {
            sentences.push(&cleaned[start..=index]);
            start = index + 1;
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

#[cfg(test)]
mod tests {
    use super::thinking_summary;

    #[test]
    fn takes_the_last_sentence() {
        let text = "The user wants a list. I will check the files. Then I will answer with the result.";
        assert_eq!(
            thinking_summary(text).as_deref(),
            Some("Then I will answer with the result.")
        );
    }

    #[test]
    fn strips_markdown_and_blank_lines() {
        let text = "## Plan\n\n- read **the** file\n- reply with `ok`\n";
        assert_eq!(thinking_summary(text).as_deref(), Some("Plan read the file reply with ok"));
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
        assert_eq!(thinking_summary("Use v1.2 now").as_deref(), Some("Use v1.2 now"));
    }
}

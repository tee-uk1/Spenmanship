//! Email layout: put the greeting on its own line and the sign-off at the bottom.
//!
//! "Hi Sam, I hope you're well. ... Thanks, Travis."
//!   ->
//! "Hi Sam,\n\nI hope you're well. ...\n\nThanks,\nTravis"

use super::capitalise_sentences;

const GREETINGS: [&str; 10] = [
    "good morning",
    "good afternoon",
    "good evening",
    "greetings",
    "morning",
    "hello",
    "dear",
    "hiya",
    "hey",
    "hi",
];

/// Lower-case words that can follow a greeting ("Hi all", "Hello team").
const GREETING_WORDS: [&str; 8] = ["all", "everyone", "team", "there", "both", "folks", "guys", "you"];
const HONORIFICS: [&str; 6] = ["mr", "mrs", "ms", "miss", "dr", "prof"];

/// Longest first, so "kind regards" wins over "regards".
const SIGN_OFFS: [&str; 21] = [
    "yours sincerely",
    "yours faithfully",
    "with best wishes",
    "all the best",
    "kind regards",
    "best regards",
    "warm regards",
    "warmest regards",
    "many thanks",
    "thanks again",
    "thanks so much",
    "thank you",
    "best wishes",
    "speak soon",
    "talk soon",
    "take care",
    "regards",
    "sincerely",
    "cheers",
    "thanks",
    "best",
];

pub fn format_email(text: &str) -> String {
    let text = text.trim();
    let (greeting, body) = split_greeting(text);
    let (body, sign_off) = split_sign_off(body);

    let mut out = String::new();
    if let Some(g) = greeting {
        out.push_str(&g);
    }
    let body = body.trim();
    if !body.is_empty() {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&capitalise_sentences(body));
    }
    if let Some(s) = sign_off {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&s);
    }
    out
}

fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.is_char_boundary(prefix.len())
        && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn is_word_boundary(text: &str, at: usize) -> bool {
    text[at..].chars().next().is_none_or(|c| !c.is_alphanumeric())
}

fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
}

fn is_name_like(word: &str) -> bool {
    let w = bare(word);
    let mut chars = w.chars();
    let Some(first) = chars.next() else { return false };
    // "I", "I'm", "I'd" start sentences, not names.
    if w == "I" || w.starts_with("I'") || w.starts_with("I’") {
        return false;
    }
    first.is_uppercase() && w.chars().count() >= 2
}

/// Returns (formatted greeting line, rest of the text).
fn split_greeting(text: &str) -> (Option<String>, &str) {
    let Some(greet) = GREETINGS
        .iter()
        .find(|g| starts_with_ci(text, g) && is_word_boundary(text, g.len()))
    else {
        return (None, text);
    };

    let mut line = capitalise_first(&text[..greet.len()]);
    let mut pos = greet.len();
    let mut names = 0;
    let mut closed_by_punct = false;

    // Up to 3 words of names after the greeting.
    loop {
        let rest = &text[pos..];
        let trimmed = rest.trim_start_matches([' ']);
        // Punctuation straight after the greeting/names ends the greeting.
        if let Some(c) = trimmed.chars().next() {
            if matches!(c, ',' | '.' | '!' | ':' | '-' | '\n') {
                pos += rest.len() - trimmed.len() + c.len_utf8();
                closed_by_punct = true;
                break;
            }
        }
        if names >= 3 {
            break;
        }
        let word_end = trimmed.find([' ', '\n']).unwrap_or(trimmed.len());
        let word = &trimmed[..word_end];
        let lower = bare(word).to_lowercase();
        let accept = is_name_like(word)
            || HONORIFICS.contains(&lower.as_str())
            || (names == 0 && GREETING_WORDS.contains(&lower.as_str()));
        if !accept || word.is_empty() {
            break;
        }
        line.push(' ');
        line.push_str(bare(word));
        if HONORIFICS.contains(&lower.as_str()) {
            line.push('.');
        }
        names += 1;
        pos += rest.len() - trimmed.len() + word.len();
        // A name ending in punctuation ("Sam," / "Sam.") closes the greeting.
        if word.ends_with([',', '.', '!', ':']) && !HONORIFICS.contains(&lower.as_str()) {
            closed_by_punct = true;
            break;
        }
    }

    let rest = text[pos..].trim_start();
    // Only split when a real message follows (not just "Hi Sam" on its own).
    // "Morning meetings are cancelled" is not a greeting: need a name or punctuation.
    if rest.split_whitespace().count() < 3 || (names == 0 && !closed_by_punct) {
        return (None, text);
    }
    line.push(',');
    (Some(line), rest)
}

/// Returns (body, formatted sign-off).
fn split_sign_off(text: &str) -> (&str, Option<String>) {
    let lower = text.to_lowercase();
    // Byte offsets are shared because lower-casing ASCII keeps lengths; bail out otherwise.
    if lower.len() != text.len() {
        return (text, None);
    }
    // Candidate starting points: start of text, start of a line, or after . ! ?
    let mut starts: Vec<usize> = vec![0];
    for (i, c) in text.char_indices() {
        if matches!(c, '.' | '!' | '?' | '\n') {
            let after = text[i + 1..].len() - text[i + 1..].trim_start().len();
            starts.push(i + 1 + after);
        }
    }
    // Use the last sentence that is a sign-off.
    for &start in starts.iter().rev() {
        if start >= text.len() {
            continue;
        }
        let Some(phrase) = SIGN_OFFS
            .iter()
            .find(|p| lower[start..].starts_with(*p) && is_word_boundary(text, start + p.len()))
        else {
            continue;
        };
        let after = text[start + phrase.len()..].trim_start_matches([',', '.', '!', ' ', '\n']);
        let after = after.trim_end_matches(['.', '!', ' ']);
        let name_words: Vec<&str> = after.split_whitespace().collect();
        // After the phrase only a name may follow (0-3 capitalised words).
        if name_words.len() > 3 || !name_words.iter().all(|w| is_name_like(w)) {
            continue;
        }
        // "Thanks." on its own at the very start is the whole message, not a sign-off.
        if start == 0 {
            return (text, None);
        }
        let mut sign = capitalise_first(&text[start..start + phrase.len()]);
        sign.push(',');
        if !name_words.is_empty() {
            sign.push('\n');
            sign.push_str(&name_words.iter().map(|w| bare(w)).collect::<Vec<_>>().join(" "));
        }
        return (&text[..start], Some(sign));
    }
    (text, None)
}

fn capitalise_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_with_comma() {
        assert_eq!(
            format_email("Hi Sam, I hope you're well. Speak later."),
            "Hi Sam,\n\nI hope you're well. Speak later."
        );
    }

    #[test]
    fn greeting_without_punctuation() {
        assert_eq!(
            format_email("Hi Sam I hope you're well."),
            "Hi Sam,\n\nI hope you're well."
        );
        assert_eq!(
            format_email("Hello team. Here is the weekly update."),
            "Hello team,\n\nHere is the weekly update."
        );
        assert_eq!(
            format_email("Dear Mr Patel, thank you for your letter of 3 May."),
            "Dear Mr. Patel,\n\nThank you for your letter of 3 May."
        );
        assert_eq!(
            format_email("Good morning everyone, the office is closed today."),
            "Good morning everyone,\n\nThe office is closed today."
        );
    }

    #[test]
    fn not_a_greeting() {
        let t = "Highlights from the meeting are below.";
        assert_eq!(format_email(t), t);
        let t = "Morning meetings are cancelled this week.";
        assert_eq!(format_email(t), t);
        assert_eq!(format_email("Hi Sam"), "Hi Sam");
    }

    #[test]
    fn sign_off_with_name() {
        assert_eq!(
            format_email("Hi Sam, the file is attached. Kind regards, Travis Gardner."),
            "Hi Sam,\n\nThe file is attached.\n\nKind regards,\nTravis Gardner"
        );
    }

    #[test]
    fn sign_off_without_name() {
        assert_eq!(
            format_email("Hi Sam, the file is attached. Let me know. Thanks."),
            "Hi Sam,\n\nThe file is attached. Let me know.\n\nThanks,"
        );
    }

    #[test]
    fn thanks_in_a_sentence_is_not_a_sign_off() {
        let t = "Hi Sam,\n\nThe file is attached. Thanks for your help with it.";
        assert_eq!(format_email("Hi Sam, the file is attached. Thanks for your help with it."), t);
    }

    #[test]
    fn keeps_existing_paragraphs() {
        assert_eq!(
            format_email("Hi Sam,\n\nFirst point.\n\nSecond point.\n\nBest,\nTravis"),
            "Hi Sam,\n\nFirst point.\n\nSecond point.\n\nBest,\nTravis"
        );
    }
}

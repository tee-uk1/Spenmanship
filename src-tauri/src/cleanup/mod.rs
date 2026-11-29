//! Rule-based text cleanup (the "Lite" tier; no language model needed).
//!
//! Turns a raw transcript into tidy text: spoken commands ("new paragraph",
//! "comma"), filler-word removal, stutter removal, punctuation tidy-up, and
//! email layout (greeting line, paragraphs, sign-off).

mod email;

use crate::stt::Segment;
use once_cell::sync::Lazy;
use regex::Regex;

#[derive(Debug, Clone, Copy)]
pub struct CleanupOptions {
    pub remove_fillers: bool,
    pub spoken_commands: bool,
    pub email: bool,
}

/// Join recognised segments, starting a new paragraph where the speaker paused
/// for a long time after finishing a sentence.
pub fn join_segments(segments: &[Segment], pauses: &[(u32, u32)], pause_paragraphs: bool) -> String {
    let mut out = String::new();
    for (i, seg) in segments.iter().enumerate() {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        if !out.is_empty() {
            let prev = &segments[i - 1];
            let ends_sentence = out.trim_end().ends_with(['.', '!', '?']);
            // A pause that overlaps the gap between the two segments.
            let paused = pauses.iter().any(|&(ps, pe)| {
                ps <= seg.start_ms.saturating_add(400) && pe + 400 >= prev.end_ms
            });
            if pause_paragraphs && ends_sentence && paused {
                out.push_str("\n\n");
            } else {
                out.push(' ');
            }
        }
        out.push_str(text);
    }
    out
}

static RE_NEW_PARAGRAPH: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)([\s,.;:!?]*)\b(?:new|next) paragraph\b[\s,.;:!?]*").unwrap());
static RE_NEW_LINE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)([\s,.;:!?]*)\b(?:new|next) line\b[\s,.;:!?]*").unwrap());
static RE_COMMA: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)[\s,.;:]*\bcomma\b[,.;:]*").unwrap());
static RE_FULL_STOP: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)[\s,.;:]*\bfull stop\b[,.;:]*").unwrap());
// "period" only counts as punctuation at the end of a line, so
// "a period of time" is left alone.
static RE_PERIOD: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?im)[\s,.;:]*\bperiod\b[.,;:]*[ \t]*$").unwrap());
static RE_QUESTION: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)[\s,.;:]*\bquestion mark\b[,.;:?]*").unwrap());
static RE_EXCLAIM: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)[\s,.;:]*\bexclamation (?:mark|point)\b[,.;:!]*").unwrap());

/// A filler between commas mid-sentence: "the report is, uh, finished" -> "the
/// report is finished". "ah" only counts here, since "Ah, I see" is real.
static RE_COMMA_FILLER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i),\s*(?:u+m+|u+h+|uhm+|e+rm+|e+r|a+h+|hmm+|mm+|like|you know)\s*,\s*").unwrap()
});
static RE_FILLER: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(?:u+m+|u+h+|uhm+|e+rm+|e+r|hmm+|mm+)\b[,.]?").unwrap());
static RE_YOU_KNOW: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)(^|[.!?]\s+|,\s*)you know,\s*").unwrap());
static RE_COMMA_LIKE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i),\s*like,").unwrap());

static RE_SPACES: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t]+").unwrap());
static RE_SPACE_BEFORE_PUNCT: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t]+([,.;:!?])").unwrap());
static RE_DOUBLE_PUNCT: Lazy<Regex> = Lazy::new(|| Regex::new(r"([,;:])[ \t]*[,.;:]+").unwrap());
static RE_STOP_THEN_COMMA: Lazy<Regex> = Lazy::new(|| Regex::new(r"([.!?])[ \t]*[,;:]+").unwrap());
static RE_LINE_START_PUNCT: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^[ \t]*[,.;:]+[ \t]*").unwrap());
static RE_LINE_EDGES: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t]*\n[ \t]*").unwrap());
static RE_MANY_NEWLINES: Lazy<Regex> = Lazy::new(|| Regex::new(r"\n{3,}").unwrap());

pub fn clean(raw: &str, opts: CleanupOptions) -> String {
    let mut t = raw.replace("\r\n", "\n");
    t = RE_SPACES.replace_all(t.trim(), " ").into_owned();

    if opts.spoken_commands {
        t = apply_spoken_commands(&t);
    }
    if opts.remove_fillers {
        t = remove_fillers(&t);
    }
    t = remove_stutters(&t);
    finish(&t, opts.email)
}

/// Final layout pass: spacing, capitals and (optionally) email layout. Run on
/// the rule-based text, or on the AI tidy-up's answer.
pub fn finish(t: &str, email: bool) -> String {
    let t = tidy(t);
    if email {
        email::format_email(&t)
    } else {
        t
    }
}

fn apply_spoken_commands(t: &str) -> String {
    // Keep the sentence-ending mark that came before the command; a new
    // paragraph after an unfinished sentence gets a full stop.
    let t = RE_NEW_PARAGRAPH.replace_all(t, |c: &regex::Captures| {
        let at_start = c.get(0).is_none_or(|m| m.start() == 0);
        match c[1].chars().find(|ch| matches!(ch, '.' | '!' | '?')) {
            Some(p) => format!("{p}\n\n"),
            None if at_start => String::new(),
            None => ".\n\n".to_string(),
        }
    });
    let t = RE_NEW_LINE.replace_all(&t, |c: &regex::Captures| {
        match c[1].chars().find(|ch| matches!(ch, '.' | '!' | '?')) {
            Some(p) => format!("{p}\n"),
            None => "\n".to_string(),
        }
    });
    let t = RE_FULL_STOP.replace_all(&t, ".");
    let t = RE_PERIOD.replace_all(&t, ".");
    let t = RE_QUESTION.replace_all(&t, "?");
    let t = RE_EXCLAIM.replace_all(&t, "!");
    let t = RE_COMMA.replace_all(&t, ",");
    t.into_owned()
}

fn remove_fillers(t: &str) -> String {
    let t = RE_COMMA_FILLER.replace_all(t, " ");
    let t = RE_FILLER.replace_all(&t, "");
    let t = RE_YOU_KNOW.replace_all(&t, "$1");
    let t = RE_COMMA_LIKE.replace_all(&t, ",");
    t.into_owned()
}

/// "I I think the the plan" -> "I think the plan". Words that are often
/// legitimately doubled ("that that", "had had") are kept.
fn remove_stutters(t: &str) -> String {
    const KEEP: [&str; 4] = ["that", "had", "is", "do"];
    let mut out = String::with_capacity(t.len());
    let mut prev_word: Option<String> = None;
    let mut pending_space = String::new();
    for piece in t.split_inclusive([' ', '\n']) {
        let (word, sep) = match piece.char_indices().last() {
            Some((i, c)) if c == ' ' || c == '\n' => (&piece[..i], &piece[i..]),
            _ => (piece, ""),
        };
        let bare: String = word.chars().filter(|c| c.is_alphanumeric() || *c == '\'').collect();
        let lower = bare.to_lowercase();
        let ends_clean = word.chars().last().is_some_and(|c| c.is_alphanumeric());
        let is_dup = !lower.is_empty()
            && !lower.chars().all(|c| c.is_ascii_digit())
            && prev_word.as_deref() == Some(lower.as_str())
            && !KEEP.contains(&lower.as_str());
        if is_dup {
            // Drop the repeated word but keep any punctuation attached to it.
            let trailing: String = word.chars().rev().take_while(|c| !c.is_alphanumeric()).collect();
            let trailing: String = trailing.chars().rev().collect();
            // Remove the space we were about to add, then re-add punctuation.
            out.push_str(&trailing);
            pending_space = sep.to_string();
            prev_word = if ends_clean { Some(lower) } else { None };
            continue;
        }
        out.push_str(&pending_space);
        out.push_str(word);
        pending_space = sep.to_string();
        prev_word = if ends_clean && !sep.contains('\n') { Some(lower) } else { None };
    }
    out.push_str(&pending_space);
    out
}

fn tidy(t: &str) -> String {
    let t = RE_SPACES.replace_all(t, " ");
    let t = RE_SPACE_BEFORE_PUNCT.replace_all(&t, "$1");
    let t = RE_DOUBLE_PUNCT.replace_all(&t, "$1");
    let t = RE_STOP_THEN_COMMA.replace_all(&t, "$1");
    let t = RE_LINE_EDGES.replace_all(&t, "\n");
    let t = RE_LINE_START_PUNCT.replace_all(&t, "");
    let t = RE_MANY_NEWLINES.replace_all(&t, "\n\n");
    let t = t.trim_matches(|c: char| c.is_whitespace() || c == ',');
    capitalise_sentences(t)
}

/// Capitalise the first letter of the text, of each line, and after . ! ?
pub(crate) fn capitalise_sentences(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut cap_next = true;
    let mut prev: Option<char> = None;
    for c in t.chars() {
        if cap_next && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            cap_next = false;
        } else {
            out.push(c);
            if c.is_alphanumeric() {
                cap_next = false;
            }
        }
        match c {
            '\n' => cap_next = true,
            ' ' if matches!(prev, Some('.') | Some('!') | Some('?')) => cap_next = true,
            _ => {}
        }
        prev = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: CleanupOptions = CleanupOptions { remove_fillers: true, spoken_commands: true, email: false };
    const EMAIL: CleanupOptions = CleanupOptions { remove_fillers: true, spoken_commands: true, email: true };

    #[test]
    fn removes_fillers() {
        assert_eq!(clean("Um, I think, uh, we should go.", ALL), "I think we should go.");
        assert_eq!(clean("So, you know, it works.", ALL), "So it works.");
        assert_eq!(clean("I like this plan.", ALL), "I like this plan.");
        assert_eq!(clean("It was, like, huge.", ALL), "It was huge.");
        assert_eq!(clean("So the report is, ah, finished.", ALL), "So the report is finished.");
        assert_eq!(clean("Ah, I see. Uh, ok.", ALL), "Ah, I see. Ok.");
    }

    #[test]
    fn keeps_words_that_look_like_fillers() {
        assert_eq!(clean("Check the user manual.", ALL), "Check the user manual.");
        assert_eq!(clean("Summer is here.", ALL), "Summer is here.");
    }

    #[test]
    fn spoken_punctuation_and_layout() {
        assert_eq!(
            clean("Hi Sam comma new paragraph thanks for the notes full stop", ALL),
            "Hi Sam,\n\nThanks for the notes."
        );
        assert_eq!(clean("Are you free question mark", ALL), "Are you free?");
        assert_eq!(clean("First item. New line. Second item.", ALL), "First item.\nSecond item.");
        assert_eq!(clean("It took a long period of time.", ALL), "It took a long period of time.");
        assert_eq!(clean("See you tomorrow period", ALL), "See you tomorrow.");
        assert_eq!(clean("Great news exclamation mark", ALL), "Great news!");
    }

    #[test]
    fn spoken_commands_can_be_disabled() {
        let opts = CleanupOptions { spoken_commands: false, ..ALL };
        assert_eq!(clean("Type the word comma here.", opts), "Type the word comma here.");
    }

    #[test]
    fn removes_stutters() {
        assert_eq!(clean("I I think the the plan works.", ALL), "I think the plan works.");
        assert_eq!(clean("I know that that is true.", ALL), "I know that that is true.");
        assert_eq!(clean("Version 2 2 is out.", ALL), "Version 2 2 is out.");
    }

    #[test]
    fn tidies_punctuation_and_capitals() {
        assert_eq!(clean("hello ,  world . next one", ALL), "Hello, world. Next one");
        assert_eq!(clean("Done., okay", ALL), "Done. Okay");
    }

    #[test]
    fn keeps_names_and_numbers() {
        let input = "Send £2,500 to Priya at 3.30pm on 14 March, ref ABC-123.";
        assert_eq!(clean(input, ALL), input);
    }

    #[test]
    fn joins_segments_with_pause_paragraphs() {
        let segs = vec![
            Segment { text: " Hi Sam, I hope you're well.".into(), start_ms: 0, end_ms: 2000 },
            Segment { text: " The report is attached.".into(), start_ms: 3800, end_ms: 5000 },
            Segment { text: " Let me know".into(), start_ms: 5100, end_ms: 6000 },
            Segment { text: " what you think.".into(), start_ms: 6100, end_ms: 7000 },
        ];
        let pauses = vec![(2100, 3700)];
        assert_eq!(
            join_segments(&segs, &pauses, true),
            "Hi Sam, I hope you're well.\n\nThe report is attached. Let me know what you think."
        );
        assert_eq!(
            join_segments(&segs, &pauses, false),
            "Hi Sam, I hope you're well. The report is attached. Let me know what you think."
        );
    }

    #[test]
    fn full_email() {
        let raw = "Hi Sam, I hope you're well. Um, I wanted to follow up on the budget for the \
                   Leeds project. New paragraph. Could you send me the latest figures by Friday? \
                   New paragraph. Thanks, Travis.";
        assert_eq!(
            clean(raw, EMAIL),
            "Hi Sam,\n\nI hope you're well. I wanted to follow up on the budget for the Leeds project.\n\n\
             Could you send me the latest figures by Friday?\n\nThanks,\nTravis"
        );
    }

    /// The AI path is clean(no email) -> AI -> finish(email); with no AI changes
    /// it must give exactly what the rules-only path gives.
    #[test]
    fn finish_after_plain_clean_matches_email_clean() {
        let raw = "Hi Sam, I hope you're well. Um, the report is attached. New paragraph. Thanks, Travis.";
        assert_eq!(finish(&clean(raw, ALL), true), clean(raw, EMAIL));
    }
}

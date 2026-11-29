//! Personalisation: the user's dictionary and snippets, applied to dictation.
//!
//! Dictionary words are used three ways:
//!   1. Listed in Whisper's prompt, so it's more likely to hear them.
//!   2. "Sounds like" mis-hearings are replaced with the right spelling.
//!   3. Passed to the AI tidy-up as spellings to keep exactly.

use crate::store::{DictionaryWord, Snippet};
use regex::{Regex, RegexBuilder};

/// Whisper's prompt is limited to ~224 tokens; leave room for the style prompt.
const MAX_PROMPT_WORDS: usize = 80;

/// Add dictionary words to Whisper's prompt.
pub fn whisper_prompt(base: &str, words: &[DictionaryWord]) -> String {
    let mut prompt = base.to_string();
    let mut budget = MAX_PROMPT_WORDS;
    let mut names = Vec::new();
    for w in words {
        let n = w.phrase.split_whitespace().count();
        if n > budget {
            break;
        }
        budget -= n;
        names.push(w.phrase.as_str());
    }
    if !names.is_empty() {
        prompt.push_str(" Names and terms: ");
        prompt.push_str(&names.join(", "));
        prompt.push('.');
    }
    prompt
}

fn whole_words(phrase: &str) -> Option<Regex> {
    let parts: Vec<String> = phrase.split_whitespace().map(regex::escape).collect();
    if parts.is_empty() {
        return None;
    }
    // "cuber netties" also matches "cuber-netties" and "cuber, netties".
    // Word boundaries only where the phrase starts/ends with a letter or digit
    // (there's no boundary before "$5" or after "C++").
    let edge = |c: Option<char>| if c.is_some_and(char::is_alphanumeric) { r"\b" } else { "" };
    let pattern = format!(
        "{}{}{}",
        edge(phrase.trim().chars().next()),
        parts.join(r"[\s,\-]+"),
        edge(phrase.trim().chars().last())
    );
    RegexBuilder::new(&pattern).case_insensitive(true).build().ok()
}

/// Replace mis-hearings with the right spelling ("shivawn" -> "Siobhan"):
/// exact "sounds like" matches first, then words that sound or look very
/// close to a dictionary word or one of its "sounds like" spellings.
pub fn apply_sounds_like(text: &str, words: &[DictionaryWord]) -> String {
    let mut out = text.to_string();
    for w in words {
        for heard in w.sounds_like.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(re) = whole_words(heard) {
                out = re.replace_all(&out, regex::NoExpand(&w.phrase)).into_owned();
            }
        }
        // Also fix the capitalisation of the word itself ("siobhan" -> "Siobhan").
        if let Some(re) = whole_words(&w.phrase) {
            out = re.replace_all(&out, regex::NoExpand(&w.phrase)).into_owned();
        }
    }
    replace_sound_alikes(&out, words)
}

static WORD: once_cell::sync::Lazy<Regex> = once_cell::sync::Lazy::new(|| Regex::new(r"\p{L}[\p{L}']*").unwrap());

/// Fuzzy pass for single-word dictionary entries. Names like "Siobhan" come out
/// differently almost every time ("shivon", "chevorn", "sioban"), so exact
/// "sounds like" lists can't cover them all.
fn replace_sound_alikes(text: &str, words: &[DictionaryWord]) -> String {
    // (spelling to use, the forms it might be heard as)
    let targets: Vec<(&str, Vec<String>)> = words
        .iter()
        .filter(|w| !w.phrase.trim().contains(char::is_whitespace))
        .map(|w| {
            let forms = std::iter::once(w.phrase.as_str())
                .chain(w.sounds_like.split(','))
                .map(|f| f.trim().to_lowercase())
                .filter(|f| !f.is_empty() && !f.contains(char::is_whitespace))
                .collect();
            (w.phrase.trim(), forms)
        })
        .collect();
    if targets.is_empty() {
        return text.to_string();
    }
    WORD.replace_all(text, |c: &regex::Captures| {
        let heard = &c[0];
        let lower = heard.to_lowercase();
        let already = targets.iter().any(|(p, _)| p.to_lowercase() == lower);
        if !already && lower.chars().count() >= 4 {
            for (phrase, forms) in &targets {
                if forms.iter().any(|f| sounds_alike(&lower, f)) {
                    return phrase.to_string();
                }
            }
        }
        heard.to_string()
    })
    .into_owned()
}

fn sounds_alike(heard: &str, form: &str) -> bool {
    // Same spelling bar one letter ("sioban" / "siobhan").
    if form.chars().count() >= 5 && edit_distance(heard, form) <= 1 {
        return true;
    }
    // Same sound ("shivon" / "chevorn" / "shivawn").
    let (a, b) = (sound_key(heard), sound_key(form));
    a.len() >= 3 && a == b
}

/// A rough "how it sounds" key for English speech, in the spirit of Metaphone:
/// vowels and silent letters dropped, sound-alike consonants merged (sh/ch,
/// v/f, b/p, d/t, c/k/g/q), and "r" before a consonant dropped (British speech).
fn sound_key(word: &str) -> String {
    let w: Vec<char> = word.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    let at = |i: usize| w.get(i).copied();
    let vowel = |c: Option<char>| matches!(c, Some('a' | 'e' | 'i' | 'o' | 'u'));
    let mut key = String::new();
    let mut i = 0;
    while i < w.len() {
        let (c, next) = (w[i], at(i + 1));
        let mut skip = 1;
        let sound = match (c, next) {
            ('s', Some('c')) if at(i + 2) == Some('h') => {
                skip = 3;
                "X"
            }
            ('s' | 'c', Some('h')) => {
                skip = 2;
                "X"
            }
            ('t', Some('h')) => {
                skip = 2;
                "0"
            }
            ('p', Some('h')) => {
                skip = 2;
                "F"
            }
            ('g', Some('h')) => {
                skip = 2;
                ""
            }
            ('c', Some('e' | 'i' | 'y')) => "S",
            ('c' | 'k' | 'q' | 'g', _) => "K",
            ('x', _) => "KS",
            ('s' | 'z', _) => "S",
            ('v' | 'f', _) => "F",
            ('b' | 'p', _) => "P",
            // "...nd" at the end often comes out as just "n".
            ('d' | 't', None) if i > 0 && w[i - 1] == 'n' => "",
            ('d' | 't', _) => "T",
            ('r', _) if !vowel(next) => "",
            ('w' | 'h' | 'y' | 'a' | 'e' | 'i' | 'o' | 'u', _) => "",
            _ => {
                key.extend(c.to_uppercase());
                ""
            }
        };
        key.push_str(sound);
        i += skip;
    }
    let mut chars: Vec<char> = key.chars().collect();
    chars.dedup();
    chars.into_iter().collect()
}

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

pub fn spellings(words: &[DictionaryWord]) -> Vec<String> {
    words.iter().map(|w| w.phrase.clone()).collect()
}

fn normalise(t: &str) -> String {
    t.chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// If the whole dictation is a snippet's trigger ("my address"), the snippet.
/// Only whole-dictation matches count, so saying "my address has changed"
/// in a sentence types what you said.
pub fn match_snippet<'a>(text: &str, snippets: &'a [Snippet]) -> Option<&'a Snippet> {
    let said = normalise(text);
    if said.is_empty() {
        return None;
    }
    snippets.iter().find(|s| normalise(&s.trigger) == said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(phrase: &str, sounds_like: &str) -> DictionaryWord {
        DictionaryWord { id: 0, phrase: phrase.into(), sounds_like: sounds_like.into() }
    }

    #[test]
    fn replaces_mishearings_with_the_right_spelling() {
        let words = [word("Siobhan", "shivawn, shiv on"), word("Kubernetes", "cuber netties")];
        assert_eq!(
            apply_sounds_like("Ask shivawn about cuber-netties. Shiv on knows.", &words),
            "Ask Siobhan about Kubernetes. Siobhan knows."
        );
        // Real words that merely start the same way are left alone.
        assert_eq!(apply_sounds_like("shivering", &words), "shivering");
    }

    /// Real mis-hearings of "Siobhan" from a test session.
    #[test]
    fn catches_sound_alike_mishearings() {
        let words = [word("Siobhan", "shivawn")];
        for heard in ["chevorn", "Shivon", "sioban", "Shavuand", "shivawn"] {
            assert_eq!(apply_sounds_like(&format!("The name {heard}."), &words), "The name Siobhan.", "{heard}");
        }
    }

    #[test]
    fn leaves_ordinary_words_alone() {
        let words = [word("Siobhan", "shivawn"), word("Kubernetes", "")];
        let text = "Seven of us will shave on Monday and have a short meeting about the session.";
        assert_eq!(apply_sounds_like(text, &words), text);
    }

    /// Everyday writing must come through untouched, whatever is in the dictionary.
    #[test]
    fn everyday_text_is_untouched() {
        let words = [
            word("Siobhan", "shivawn"),
            word("Travis", ""),
            word("Kubernetes", "cuber netties"),
            word("Niamh", "neeve"),
            word("Leeds", ""),
            word("Sean", "shawn"),
        ];
        let text = "Thanks for sending the report over this morning. I have read through the figures and \
            they look sensible, although the travel budget seems high for the second quarter. Could we \
            schedule a short meeting next week to discuss it? Tuesday or Wednesday afternoon would suit me, \
            otherwise Thursday morning is fine. Please also check the shared drive, because several files \
            have moved since the last review and some links are broken. Seven people need access before \
            the deadline, so send the invitation today if you can. Shaving a few days off the plan is \
            possible, but only if everyone agrees. Have a lovely weekend, and thanks again for the help. \
            The new version should arrive soon, and the service never shows errors when it travels slowly.";
        assert_eq!(apply_sounds_like(text, &words), text);
    }

    #[test]
    fn sound_keys() {
        assert_eq!(sound_key("shivawn"), "XFN");
        assert_eq!(sound_key("chevorn"), "XFN");
        assert_eq!(sound_key("seven"), "SFN");
        assert_eq!(edit_distance("sioban", "siobhan"), 1);
    }

    #[test]
    fn fixes_the_capitals_of_dictionary_words() {
        let words = [word("GitHub", "")];
        assert_eq!(apply_sounds_like("push it to github today", &words), "push it to GitHub today");
    }

    #[test]
    fn special_characters_in_words_are_literal() {
        let words = [word("C++", ""), word("$5 deal", "five dollar deal")];
        assert_eq!(apply_sounds_like("the five dollar deal", &words), "the $5 deal");
    }

    #[test]
    fn whisper_prompt_lists_words_within_budget() {
        let words: Vec<_> = (0..200).map(|i| word(&format!("Term{i}"), "")).collect();
        let p = whisper_prompt("Hello.", &words);
        assert!(p.starts_with("Hello. Names and terms: Term0, Term1"));
        assert!(p.split_whitespace().count() < MAX_PROMPT_WORDS + 10);
        assert_eq!(whisper_prompt("Hello.", &[]), "Hello.");
    }

    #[test]
    fn snippets_match_only_the_whole_dictation() {
        let snippets = [Snippet { id: 1, trigger: "my address".into(), body: "1 High St".into() }];
        assert_eq!(match_snippet("My address.", &snippets).unwrap().body, "1 High St");
        assert!(match_snippet("My address has changed.", &snippets).is_none());
        assert!(match_snippet("", &snippets).is_none());
    }
}

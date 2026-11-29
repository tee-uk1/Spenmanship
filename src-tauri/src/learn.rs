//! Learning from corrections: when the user fixes a dictation, compare what was
//! typed with their fixed version and suggest dictionary entries for the names
//! and terms they corrected ("chevorn" -> "Siobhan").
//!
//! Suggestions are deliberately cautious. A dictionary entry changes every
//! future dictation, so ordinary words ("there" -> "their") are never
//! suggested, and common words are never used as "sounds like" spellings.

use crate::store::DictionaryWord;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    /// The right spelling, e.g. "Siobhan".
    pub phrase: String,
    /// What the speech model wrote instead (may be empty, e.g. for "github" -> "GitHub").
    pub sounds_like: String,
}

/// Corrections longer than this are rewrites, not fixed words.
const MAX_WORDS: usize = 3;

/// Suggest dictionary entries from a correction of `before` into `after`.
pub fn suggest(before: &str, after: &str, dictionary: &[DictionaryWord]) -> Vec<Suggestion> {
    let a = tokens(before);
    let b = tokens(after);
    let mut out: Vec<Suggestion> = Vec::new();
    for (old, new) in changes(&a, &b) {
        if old.is_empty() || new.is_empty() || old.len() > MAX_WORDS || new.len() > MAX_WORDS {
            continue;
        }
        if !new.iter().any(|t| is_term(t)) {
            continue;
        }
        let phrase = new.join(" ");
        let heard = old.join(" ").to_lowercase();
        let only_case = heard == phrase.to_lowercase();
        // Never turn everyday words into mis-hearings: "see you" -> "Siobhan"
        // would rewrite every "see you" from then on.
        let sounds_like = if only_case || old.iter().all(|t| is_common(t)) { String::new() } else { heard };
        if already_known(dictionary, &phrase, &sounds_like) || out.iter().any(|s| s.phrase == phrase) {
            continue;
        }
        out.push(Suggestion { phrase, sounds_like });
    }
    out
}

fn already_known(dictionary: &[DictionaryWord], phrase: &str, sounds_like: &str) -> bool {
    dictionary.iter().any(|w| {
        w.phrase == phrase
            && (sounds_like.is_empty()
                || w.sounds_like.split(',').any(|s| s.trim().eq_ignore_ascii_case(sounds_like)))
    })
}

/// Words with surrounding punctuation removed ("Siobhan," -> "Siobhan").
fn tokens(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || "+#&@".contains(c))).to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// A name, acronym or term: has a capital (other than a common word at the
/// start of a sentence), a digit, or a symbol such as "C++".
fn is_term(token: &str) -> bool {
    let has_capital = token.chars().any(char::is_uppercase);
    let has_digit = token.chars().any(|c| c.is_ascii_digit());
    let has_symbol = token.chars().any(|c| "+#&@".contains(c));
    (has_capital && !is_common(token)) || has_digit || has_symbol
}

fn is_common(token: &str) -> bool {
    COMMON.contains(token.to_lowercase().as_str())
}

/// The changed stretches between two word lists, as (old words, new words),
/// using the longest common subsequence of words.
fn changes<'a>(a: &'a [String], b: &'a [String]) -> Vec<(&'a [String], &'a [String])> {
    let (n, m) = (a.len(), b.len());
    // lcs[i][j] = length of the LCS of a[i..] and b[j..]
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut si, mut sj) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            if si < i || sj < j {
                out.push((&a[si..i], &b[sj..j]));
            }
            i += 1;
            j += 1;
            si = i;
            sj = j;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            j += 1;
        } else {
            i += 1;
        }
    }
    if si < n || sj < m {
        out.push((&a[si..], &b[sj..]));
    }
    out
}

/// Combine two comma-separated "sounds like" lists without repeats.
pub fn merge_sounds_like(existing: &str, new: &str) -> String {
    let mut seen = HashSet::new();
    existing
        .split(',')
        .chain(new.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Everyday English words (the most frequent few hundred). Corrections to or
/// from these are left alone.
static COMMON: once_cell::sync::Lazy<HashSet<&'static str>> = once_cell::sync::Lazy::new(|| {
    "a about above after again against all almost also always am an and another any anyone anything are \
     around as ask at away back bad be because been before being below best better between big both bring \
     but buy by call came can can't come could day did didn't do does doesn't doing don't done down during \
     each early easy either else end enough even ever every everyone everything far feel few find fine first \
     for found friday from full get getting give go going good got great had has hasn't have haven't having he \
     he's hear her here hers herself hi him himself his hope how however i i'd i'll i'm i've if in into is \
     isn't it it's its itself just keep kind know last late later least left less let let's like little long \
     look lot love made make many may maybe me mean meet might mine monday more morning most much must my \
     myself need never new next nice night no nor not nothing now of off often oh ok okay old on once one \
     only or other our ours ourselves out over own part people place please put quite rather really right \
     said same saturday saw say see seem seen send set seven she she's should show since six so some \
     someone something sometimes soon sorry start still such sunday sure take talk tell than thank thanks \
     that that's the their theirs them themselves then there there's these they they're thing things think \
     this those though three through thursday till time to today together told tomorrow too took try tuesday \
     two under until up upon us use used very wait want was wasn't way we we'll we're we've wednesday week \
     well went were weren't what what's when where whether which while who whole whom whose why will wish \
     with within without won't work would wouldn't write yeah year yes yesterday yet you you'd you'll \
     you're you've your yours yourself yourselves"
        .split_whitespace()
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    fn s(phrase: &str, sounds_like: &str) -> Suggestion {
        Suggestion { phrase: phrase.into(), sounds_like: sounds_like.into() }
    }

    #[test]
    fn suggests_a_corrected_name() {
        let out = suggest("Ask chevorn about the report.", "Ask Siobhan about the report.", &[]);
        assert_eq!(out, vec![s("Siobhan", "chevorn")]);
    }

    #[test]
    fn suggests_multi_word_terms_and_capital_fixes() {
        assert_eq!(
            suggest("We moved to cuber netties last week.", "We moved to Kubernetes last week.", &[]),
            vec![s("Kubernetes", "cuber netties")]
        );
        assert_eq!(suggest("push it to github", "push it to GitHub", &[]), vec![s("GitHub", "")]);
        assert_eq!(suggest("I use c plus plus", "I use C++", &[]), vec![s("C++", "c plus plus")]);
    }

    #[test]
    fn ignores_everyday_word_fixes_and_rewrites() {
        assert!(suggest("Put it over there.", "Put it over their.", &[]).is_empty());
        assert!(suggest("the meeting is at noon", "The meeting is at noon.", &[]).is_empty());
        assert!(suggest("Thanks for that", "Thanks for that, see you on Friday", &[]).is_empty());
        assert!(suggest(
            "I think we should probably move the whole thing",
            "Let's postpone the launch until Q3 when the team is back",
            &[]
        )
        .is_empty());
    }

    #[test]
    fn common_words_are_never_used_as_sounds_like() {
        // "seven" is a real word: suggest the name, but don't map "seven" to it.
        assert_eq!(suggest("Tell seven I said hi", "Tell Siobhan I said hi", &[]), vec![s("Siobhan", "")]);
    }

    #[test]
    fn skips_what_the_dictionary_already_knows() {
        let dict = [DictionaryWord { id: 1, phrase: "Siobhan".into(), sounds_like: "shivawn, chevorn".into() }];
        assert!(suggest("Ask chevorn", "Ask Siobhan", &dict).is_empty());
        assert_eq!(suggest("Ask shivon", "Ask Siobhan", &dict), vec![s("Siobhan", "shivon")]);
    }

    #[test]
    fn finds_several_changes_in_one_fix() {
        let out = suggest("chevorn and neeve are in leeds", "Siobhan and Niamh are in Leeds", &[]);
        assert_eq!(out, vec![s("Siobhan", "chevorn"), s("Niamh", "neeve"), s("Leeds", "")]);
    }

    #[test]
    fn merges_sounds_like_lists() {
        assert_eq!(merge_sounds_like("shivawn, chevorn", "Chevorn, shivon"), "shivawn, chevorn, shivon");
        assert_eq!(merge_sounds_like("", "shivon"), "shivon");
    }
}

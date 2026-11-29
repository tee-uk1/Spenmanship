//! Per-app writing styles: casual in chat apps, formal in email, raw in code
//! editors. Styles are simple, predictable rules, so they work the same with or
//! without the AI tidy-up (and on Lite PCs).

use crate::context::ForegroundApp;
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// The usual tidy-up.
    #[default]
    Normal,
    /// Chat messages: no full stop at the end of a one-line message.
    Casual,
    /// Email and documents: contractions written out ("don't" -> "do not").
    Formal,
    /// Code editors and terminals: no AI rewrite and no email layout, just your words.
    Raw,
}

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Normal => "normal",
            Style::Casual => "casual",
            Style::Formal => "formal",
            Style::Raw => "raw",
        }
    }
}

/// "Use this style in this app." `app` is a program name ending in ".exe"
/// (e.g. "slack.exe"), or words to look for in the window title (e.g. "Gmail"),
/// which is how websites open in a browser are recognised.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStyle {
    pub app: String,
    pub style: Style,
}

pub fn default_app_styles() -> Vec<AppStyle> {
    let rule = |app: &str, style| AppStyle { app: app.into(), style };
    use Style::*;
    vec![
        // Chat
        rule("slack.exe", Casual),
        rule("discord.exe", Casual),
        rule("whatsapp.exe", Casual),
        rule("whatsapp.root.exe", Casual),
        rule("ms-teams.exe", Casual),
        rule("telegram.exe", Casual),
        rule("signal.exe", Casual),
        rule("WhatsApp", Casual),
        rule("Messenger", Casual),
        rule("Slack", Casual),
        rule("Discord", Casual),
        // Email and documents
        rule("outlook.exe", Formal),
        rule("olk.exe", Formal),
        rule("thunderbird.exe", Formal),
        rule("winword.exe", Formal),
        rule("Gmail", Formal),
        rule("Outlook", Formal),
        // Code editors and terminals
        rule("code.exe", Raw),
        rule("cursor.exe", Raw),
        rule("windsurf.exe", Raw),
        rule("zed.exe", Raw),
        rule("devenv.exe", Raw),
        rule("idea64.exe", Raw),
        rule("pycharm64.exe", Raw),
        rule("windowsterminal.exe", Raw),
    ]
}

/// The style for the app in front. Program-name rules win over title rules, so
/// a code editor with "Slack" in its title is still a code editor.
pub fn style_for(app: &ForegroundApp, rules: &[AppStyle]) -> Style {
    let process = app.process.to_lowercase();
    let by_process = rules.iter().find(|r| {
        let a = r.app.trim().to_lowercase();
        a.ends_with(".exe") && a == process
    });
    if let Some(r) = by_process {
        return r.style;
    }
    let title = app.title.to_lowercase();
    rules
        .iter()
        .filter(|r| !r.app.trim().to_lowercase().ends_with(".exe"))
        .find(|r| contains_words(&title, &r.app.trim().to_lowercase()))
        .map(|r| r.style)
        .unwrap_or_default()
}

/// Whole-word "contains", so "Slack" doesn't match "slacking".
fn contains_words(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack.match_indices(needle).any(|(i, _)| {
        let before = haystack[..i].chars().next_back();
        let after = haystack[i + needle.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// Apply a style to finished text.
pub fn apply(style: Style, text: &str) -> String {
    match style {
        Style::Normal | Style::Raw => text.to_string(),
        Style::Casual => casual(text),
        Style::Formal => expand_contractions(text),
    }
}

/// One-line chat messages don't end in a full stop. Question and exclamation
/// marks stay, and so does "etc." and the like.
fn casual(text: &str) -> String {
    let t = text.trim_end();
    if t.contains('\n') || t.ends_with("..") {
        return text.to_string();
    }
    let sentences = t.matches(['.', '?', '!']).count();
    match t.strip_suffix('.') {
        Some(rest) if sentences == 1 && !ends_with_abbreviation(rest) => rest.to_string(),
        _ => text.to_string(),
    }
}

fn ends_with_abbreviation(t: &str) -> bool {
    let last = t.rsplit(char::is_whitespace).next().unwrap_or("").to_lowercase();
    matches!(last.as_str(), "etc" | "e.g" | "i.e" | "approx" | "vs")
}

static CONTRACTION: once_cell::sync::Lazy<Regex> = once_cell::sync::Lazy::new(|| {
    Regex::new(r"(?i)\b([a-z]+)['\u{2019}](t|re|ve|ll|m|s)\b(\s+(?:been|got)\b)?").unwrap()
});

/// "don't" -> "do not", "we're" -> "we are", "it's been" -> "it has been".
/// Ambiguous ones ("he'd", "she's") are left as they are.
fn expand_contractions(text: &str) -> String {
    CONTRACTION
        .replace_all(text, |c: &Captures| {
            let (word, end, after) = (&c[1], c[2].to_lowercase(), c.get(3).map_or("", |m| m.as_str()));
            let lower = word.to_lowercase();
            let expanded: Option<String> = match end.as_str() {
                "t" => match lower.as_str() {
                    "can" => Some("cannot".into()),
                    "won" => Some("will not".into()),
                    "shan" => Some("shall not".into()),
                    w if w.ends_with('n') && w.len() > 2 => Some(format!("{} not", &word[..word.len() - 1])),
                    _ => None,
                },
                "re" => Some(format!("{word} are")),
                "ve" => Some(format!("{word} have")),
                "ll" => Some(format!("{word} will")),
                "m" if lower == "i" => Some(format!("{word} am")),
                "s" if matches!(lower.as_str(), "it" | "that" | "there" | "what" | "here" | "let") => {
                    if lower == "let" {
                        None // "let's" is fine even in formal writing
                    } else if after.is_empty() {
                        Some(format!("{word} is"))
                    } else {
                        Some(format!("{word} has"))
                    }
                }
                _ => None,
            };
            match expanded {
                Some(e) => format!("{}{after}", match_case(word, &e)),
                None => c[0].to_string(),
            }
        })
        .into_owned()
}

/// "Don't" -> "Do not", "DON'T" -> "DO NOT".
fn match_case(original: &str, expanded: &str) -> String {
    if original.len() > 1 && original.chars().all(|c| !c.is_lowercase()) {
        return expanded.to_uppercase();
    }
    let mut out = expanded.to_string();
    if original.chars().next().is_some_and(char::is_uppercase) {
        let mut chars = out.chars();
        if let Some(first) = chars.next() {
            out = first.to_uppercase().chain(chars).collect();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(process: &str, title: &str) -> ForegroundApp {
        ForegroundApp { process: process.into(), title: title.into() }
    }

    #[test]
    fn picks_the_style_for_the_app_in_front() {
        let rules = default_app_styles();
        assert_eq!(style_for(&app("slack.exe", "general"), &rules), Style::Casual);
        assert_eq!(style_for(&app("outlook.exe", "Inbox"), &rules), Style::Formal);
        assert_eq!(style_for(&app("code.exe", "main.rs - Slack bot"), &rules), Style::Raw);
        assert_eq!(style_for(&app("chrome.exe", "Inbox (3) - Gmail"), &rules), Style::Formal);
        assert_eq!(style_for(&app("chrome.exe", "(2) WhatsApp"), &rules), Style::Casual);
        assert_eq!(style_for(&app("chrome.exe", "Slacking off - YouTube"), &rules), Style::Normal);
        assert_eq!(style_for(&app("notepad.exe", "Untitled"), &rules), Style::Normal);
    }

    #[test]
    fn casual_drops_the_final_full_stop_of_a_one_liner() {
        assert_eq!(apply(Style::Casual, "Sounds good, see you at 4."), "Sounds good, see you at 4");
        assert_eq!(apply(Style::Casual, "Are you coming?"), "Are you coming?");
        assert_eq!(apply(Style::Casual, "Sure. See you then."), "Sure. See you then.");
        assert_eq!(apply(Style::Casual, "Bring snacks, drinks etc."), "Bring snacks, drinks etc.");
        assert_eq!(apply(Style::Casual, "Hi.\n\nThanks."), "Hi.\n\nThanks.");
    }

    #[test]
    fn formal_writes_out_contractions() {
        assert_eq!(
            apply(Style::Formal, "I'm sorry, we can't make it and don't think it's possible."),
            "I am sorry, we cannot make it and do not think it is possible."
        );
        assert_eq!(
            apply(Style::Formal, "It's been a while. We'll call. They won't. DON'T"),
            "It has been a while. We will call. They will not. DO NOT"
        );
        assert_eq!(apply(Style::Formal, "Let's meet. He's here. She'd go."), "Let's meet. He's here. She'd go.");
        assert_eq!(apply(Style::Formal, "They\u{2019}re late"), "They are late");
    }

    #[test]
    fn normal_and_raw_leave_text_alone() {
        assert_eq!(apply(Style::Normal, "Don't."), "Don't.");
        assert_eq!(apply(Style::Raw, "Don't."), "Don't.");
    }
}

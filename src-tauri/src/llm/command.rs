//! Command mode: rewrite selected text the way the user asks ("make this
//! shorter", "turn this into bullet points", "translate to Spanish").
//!
//! Unlike the tidy-up, this is meant to change the text, so the only checks
//! are that the answer isn't empty and isn't chatter around the text.

use super::{cleanup::strip_wrapping, Generation, LlmEngine, Role};
use anyhow::{bail, Result};
use std::time::Duration;

/// About 1,000 words. The model's memory has room for the text, the
/// instruction and an answer of similar length.
pub const MAX_CHARS: usize = 6000;

const SYSTEM: &str = "\
You edit text for the user. Each message has an instruction and a text. \
Apply the instruction to the text and reply with the new text only: \
no introduction, no explanation, no quotation marks. \
Keep the text's language unless the instruction asks for a translation, \
and keep its line breaks and lists unless the instruction changes them.";

const EXAMPLE: (&str, &str, &str) = (
    "make this more polite",
    "Send me the file now.",
    "Could you please send me the file when you have a moment?",
);

fn request(instruction: &str, text: &str) -> String {
    format!("Instruction: {instruction}\n\nText:\n{text}")
}

/// The messages sent to the model (separate so the prompt can be tested).
pub fn messages(instruction: &str, text: &str) -> Vec<(Role, String)> {
    let (ex_instruction, ex_text, ex_answer) = EXAMPLE;
    vec![
        (Role::System, SYSTEM.to_string()),
        (Role::User, request(ex_instruction, ex_text)),
        (Role::Assistant, ex_answer.to_string()),
        (Role::User, request(instruction.trim(), text)),
    ]
}

pub fn rewrite(engine: &dyn LlmEngine, instruction: &str, text: &str, deadline: Duration) -> Result<String> {
    if text.trim().is_empty() {
        bail!("Select some text first");
    }
    if text.chars().count() > MAX_CHARS {
        bail!("That's a lot of text. Command mode works on up to about 1,000 words at a time");
    }
    let gen = Generation { max_tokens: (text.chars().count() / 2 + 300).min(2000), deadline };
    let answer = engine.chat(&messages(instruction, text), &gen)?;
    let answer = clean_answer(&answer);
    if answer.trim().is_empty() {
        bail!("The AI model didn't come up with anything");
    }
    Ok(answer)
}

/// Remove "Here is the shorter version:" and similar wrapping.
fn clean_answer(answer: &str) -> String {
    let mut a = answer.trim();
    if let Some((first, rest)) = a.split_once('\n') {
        let f = first.trim().to_lowercase();
        let intro = f.ends_with(':') && (f.starts_with("here") || f.starts_with("sure") || f.starts_with("certainly"));
        if intro && !rest.trim().is_empty() {
            a = rest.trim();
        }
    }
    let a = a.strip_prefix("Text:").map(str::trim_start).unwrap_or(a);
    strip_wrapping(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;

    struct Fake(String, Mutex<Vec<(Role, String)>>);
    impl LlmEngine for Fake {
        fn chat(&self, messages: &[(Role, String)], _: &Generation) -> Result<String> {
            *self.1.lock() = messages.to_vec();
            Ok(self.0.clone())
        }
    }
    fn fake(answer: &str) -> Fake {
        Fake(answer.into(), Mutex::new(Vec::new()))
    }
    const T: Duration = Duration::from_secs(5);

    #[test]
    fn sends_the_instruction_and_the_text() {
        let e = fake("Meeting moved to 4.");
        let out = rewrite(&e, " make this shorter ", "The meeting has been moved to 4pm today.", T).unwrap();
        assert_eq!(out, "Meeting moved to 4.");
        let sent = e.1.lock();
        assert_eq!(sent.last().unwrap().1, "Instruction: make this shorter\n\nText:\nThe meeting has been moved to 4pm today.");
    }

    #[test]
    fn removes_chatter_around_the_answer() {
        assert_eq!(clean_answer("Here is the shorter version:\nMeeting at 4."), "Meeting at 4.");
        assert_eq!(clean_answer("Sure:\n\n- one\n- two"), "- one\n- two");
        assert_eq!(clean_answer("\"Hola, ¿qué tal?\""), "Hola, ¿qué tal?");
        // A real first line ending in a colon stays.
        assert_eq!(clean_answer("Agenda:\n- one"), "Agenda:\n- one");
    }

    #[test]
    fn refuses_empty_or_huge_selections() {
        let e = fake("x");
        assert!(rewrite(&e, "shorter", "   ", T).is_err());
        assert!(rewrite(&e, "shorter", &"word ".repeat(2000), T).is_err());
        assert!(rewrite(&fake("  "), "shorter", "Some text.", T).is_err());
    }
}

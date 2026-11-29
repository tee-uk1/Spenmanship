//! User settings, stored as JSON in the app's data folder.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Lite,
    Balanced,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InsertMethod {
    /// Put the text on the clipboard, press Ctrl+V, then restore the clipboard.
    Paste,
    /// Type the text as keystrokes (slower, for apps that block paste).
    Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailFormatting {
    /// Only when the app in front looks like an email client (Outlook, Gmail...).
    Auto,
    Always,
    Off,
}

/// How long dictations are kept in History.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKeep {
    Forever,
    Days30,
    Days7,
    /// Don't save dictations at all.
    Off,
}

impl HistoryKeep {
    /// Days to keep, or `None` for forever. `Some(0)` means keep nothing.
    pub fn days(self) -> Option<i64> {
        match self {
            HistoryKeep::Forever => None,
            HistoryKeep::Days30 => Some(30),
            HistoryKeep::Days7 => Some(7),
            HistoryKeep::Off => Some(0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Global shortcut, e.g. "Ctrl+Shift+Space".
    pub hotkey: String,
    /// Microphone id (cpal device id). `None` = Windows default microphone.
    pub microphone: Option<String>,
    /// Id of the speech model from the model registry.
    pub model: Option<String>,
    /// "auto" or an ISO language code such as "en".
    pub language: String,
    pub tier: Option<Tier>,
    pub insert_method: InsertMethod,
    pub remove_fillers: bool,
    pub spoken_commands: bool,
    pub email_formatting: EmailFormatting,
    /// Start a new paragraph after a long pause (email formatting only).
    pub pause_paragraphs: bool,
    pub trailing_space: bool,
    /// Ask Whisper to be more thorough (beam search). Slower, a little more accurate.
    pub accurate_decoding: bool,
    /// AI tidy-up with the built-in language model. `None` until first start,
    /// when it's switched on unless the PC is in the Lite tier.
    pub ai_tidy: Option<bool>,
    /// Id of the AI tidy-up model from the model registry.
    pub llm_model: Option<String>,
    pub history_keep: HistoryKeep,
    pub first_run_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+Shift+Space".into(),
            microphone: None,
            model: None,
            language: "en".into(),
            tier: None,
            insert_method: InsertMethod::Paste,
            remove_fillers: true,
            spoken_commands: true,
            email_formatting: EmailFormatting::Auto,
            pause_paragraphs: true,
            trailing_space: true,
            accurate_decoding: false,
            ai_tidy: None,
            llm_model: None,
            history_keep: HistoryKeep::Days30,
            first_run_done: false,
        }
    }
}

impl Settings {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    pub fn load(data_dir: &Path) -> Self {
        match std::fs::read_to_string(Self::path(data_dir)) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                log::warn!("settings file unreadable, using defaults: {e}");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, data_dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let tmp = data_dir.join("settings.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, Self::path(data_dir))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"hotkey":"F9"}"#).unwrap();
        assert_eq!(s.hotkey, "F9");
        assert!(s.remove_fillers);
        assert_eq!(s.insert_method, InsertMethod::Paste);
    }
}

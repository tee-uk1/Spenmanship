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

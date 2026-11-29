//! Speech-to-text. Every engine implements [`SpeechEngine`] so new open models
//! (e.g. Parakeet via sherpa-onnx in Phase 3) can be added without touching the pipeline.

pub mod whisper;

use anyhow::Result;

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub text: String,
    pub start_ms: u32,
    pub end_ms: u32,
}

#[derive(Debug, Clone, Default)]
pub struct SttOptions {
    /// ISO code such as "en", or `None` for auto-detect.
    pub language: Option<String>,
    /// Text that steers spelling and punctuation style (names, jargon...).
    pub prompt: Option<String>,
    /// Slower but slightly more accurate decoding.
    pub accurate: bool,
}

pub trait SpeechEngine: Send + Sync {
    /// Transcribe 16 kHz mono audio.
    fn transcribe(&self, audio: &[f32], opts: &SttOptions) -> Result<Vec<Segment>>;
    /// Whether this model only understands English.
    fn english_only(&self) -> bool;
}

/// Whisper sometimes "hears" these in silence or noise.
pub fn is_non_speech(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return true;
    }
    let bracketed = (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')'));
    bracketed || t == "..." || t.chars().all(|c| !c.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_non_speech_markers() {
        assert!(is_non_speech(" [BLANK_AUDIO]"));
        assert!(is_non_speech("(music)"));
        assert!(is_non_speech(" ..."));
        assert!(!is_non_speech(" Hello there."));
    }
}

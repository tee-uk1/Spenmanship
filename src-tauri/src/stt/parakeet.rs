//! NVIDIA Parakeet TDT (via sherpa-onnx, compiled into Spenmanship): faster
//! than Whisper on an ordinary CPU and very accurate, for English and 24 other
//! European languages. It writes punctuation and capitals itself.

use super::{Segment, SpeechEngine, SttOptions};
use anyhow::{anyhow, Result};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};
use std::path::Path;

pub struct ParakeetEngine {
    recognizer: OfflineRecognizer,
}

fn thread_count() -> i32 {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    (n.saturating_sub(1)).clamp(1, 8) as i32
}

impl ParakeetEngine {
    /// Load from the model folder (encoder, decoder, joiner and tokens).
    pub fn load(dir: &Path) -> Result<Self> {
        let file = |name: &str| -> Result<String> {
            let p = dir.join(name);
            anyhow::ensure!(p.is_file(), "Model file missing: {}", p.display());
            Ok(p.to_string_lossy().into_owned())
        };
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: Some(file("encoder.int8.onnx")?),
            decoder: Some(file("decoder.int8.onnx")?),
            joiner: Some(file("joiner.int8.onnx")?),
        };
        config.model_config.tokens = Some(file("tokens.txt")?);
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.num_threads = thread_count();
        config.decoding_method = Some("greedy_search".into());
        let recognizer =
            OfflineRecognizer::create(&config).ok_or_else(|| anyhow!("Could not load the Parakeet model"))?;
        Ok(Self { recognizer })
    }
}

impl SpeechEngine for ParakeetEngine {
    fn transcribe(&self, audio: &[f32], _opts: &SttOptions) -> Result<Vec<Segment>> {
        // Parakeet picks the language itself and has no prompt; the dictionary
        // is applied afterwards (sounds-like fixes and the AI tidy-up).
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(crate::audio::TARGET_RATE as i32, audio);
        self.recognizer.decode(&stream);
        let result = stream.get_result().ok_or_else(|| anyhow!("Parakeet returned no result"))?;
        let audio_ms = (audio.len() as u64 * 1000 / crate::audio::TARGET_RATE as u64) as u32;
        Ok(sentences(&result.tokens, result.timestamps.as_deref(), &result.text, audio_ms))
    }

    fn english_only(&self) -> bool {
        false
    }
}

/// Split the result into sentences with start and end times, so long pauses
/// between sentences can start new paragraphs (as with Whisper's segments).
fn sentences(tokens: &[String], timestamps: Option<&[f32]>, text: &str, audio_ms: u32) -> Vec<Segment> {
    let whole = || {
        let t = text.trim();
        if t.is_empty() { vec![] } else { vec![Segment { text: t.to_string(), start_ms: 0, end_ms: audio_ms }] }
    };
    let Some(times) = timestamps.filter(|t| t.len() == tokens.len() && !t.is_empty()) else {
        return whole();
    };
    let ms = |s: f32| (s.max(0.0) * 1000.0) as u32;
    let mut out = Vec::new();
    let mut current = String::new();
    let mut start = 0;
    for (i, tok) in tokens.iter().enumerate() {
        let piece = tok.replace('\u{2581}', " ");
        if current.trim().is_empty() {
            start = i;
        }
        current.push_str(&piece);
        let next_starts_word = tokens.get(i + 1).is_none_or(|n| n.starts_with(['\u{2581}', ' ']));
        if piece.trim_end().ends_with(['.', '?', '!']) && next_starts_word {
            let end = times.get(i + 1).copied().map(ms).unwrap_or(audio_ms);
            out.push(Segment { text: current.trim().to_string(), start_ms: ms(times[start]), end_ms: end });
            current.clear();
        }
    }
    if !current.trim().is_empty() {
        out.push(Segment { text: current.trim().to_string(), start_ms: ms(times[start]), end_ms: audio_ms });
    }
    // Something odd about the tokens: fall back to the plain text.
    let joined: String = out.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
    if joined.split_whitespace().ne(text.split_whitespace()) {
        return whole();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn splits_into_timed_sentences() {
        let tokens = toks(&["\u{2581}Hi", "\u{2581}Sam", ".", "\u{2581}See", "\u{2581}you", "\u{2581}at", "\u{2581}4", "."]);
        let times = [0.1, 0.4, 0.7, 2.9, 3.2, 3.4, 3.6, 3.8];
        let s = sentences(&tokens, Some(&times), " Hi Sam. See you at 4.", 4500);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].text.as_str(), s[0].start_ms, s[0].end_ms), ("Hi Sam.", 100, 2900));
        assert_eq!((s[1].text.as_str(), s[1].start_ms, s[1].end_ms), ("See you at 4.", 2900, 4500));
    }

    #[test]
    fn decimals_are_not_sentence_ends() {
        let tokens = toks(&["\u{2581}It", "\u{2581}costs", "\u{2581}3", ".", "5", "\u{2581}pounds"]);
        let times = [0.0, 0.2, 0.5, 0.6, 0.7, 0.9];
        let s = sentences(&tokens, Some(&times), "It costs 3.5 pounds", 1500);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].text, "It costs 3.5 pounds");
    }

    #[test]
    fn falls_back_to_the_plain_text() {
        let s = sentences(&[], None, " Hello there. ", 1000);
        assert_eq!(s, vec![Segment { text: "Hello there.".into(), start_ms: 0, end_ms: 1000 }]);
        assert!(sentences(&[], None, "  ", 1000).is_empty());
    }
}

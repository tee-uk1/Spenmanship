//! Simple energy-based processing of 16 kHz mono audio: silence trimming,
//! gain normalisation and pause detection.

use super::TARGET_RATE;

const FRAME_MS: usize = 20;
const FRAME: usize = TARGET_RATE as usize * FRAME_MS / 1000;

fn frame_rms(audio: &[f32]) -> Vec<f32> {
    audio
        .chunks(FRAME)
        .map(|f| (f.iter().map(|v| v * v).sum::<f32>() / f.len().max(1) as f32).sqrt())
        .collect()
}

/// Speech/silence threshold, adapted to the background noise of this recording.
fn threshold(rms: &[f32]) -> f32 {
    if rms.is_empty() {
        return 0.0;
    }
    let mut sorted = rms.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let noise = sorted[sorted.len() / 10]; // 10th percentile ~ background noise
    let loud = sorted[sorted.len() * 95 / 100];
    // Somewhere between the noise floor and the loud parts, never absurdly low.
    (noise * 3.0).max(loud * 0.08).max(0.002)
}

pub struct Prepared {
    pub audio: Vec<f32>,
    /// Pauses (start_ms, end_ms) inside the trimmed audio.
    pub pauses: Vec<(u32, u32)>,
    /// True when the recording seems to contain no speech at all.
    pub silent: bool,
}

/// Trim leading/trailing silence, normalise quiet recordings, and find long pauses.
pub fn prepare(audio: &[f32], min_pause_ms: u32) -> Prepared {
    let rms = frame_rms(audio);
    let th = threshold(&rms);
    let voiced: Vec<bool> = rms.iter().map(|&r| r > th).collect();
    let voiced_frames = voiced.iter().filter(|v| **v).count();
    let peak = audio.iter().fold(0f32, |m, v| m.max(v.abs()));

    // Less than ~150 ms of anything above the threshold, or practically no signal.
    if voiced_frames * FRAME_MS < 150 || peak < 0.003 {
        return Prepared { audio: Vec::new(), pauses: Vec::new(), silent: true };
    }

    let first = voiced.iter().position(|v| *v).unwrap_or(0);
    let last = voiced.iter().rposition(|v| *v).unwrap_or(voiced.len() - 1);
    let pad = 250 / FRAME_MS; // keep 250 ms either side
    let start_f = first.saturating_sub(pad);
    let end_f = (last + pad + 1).min(voiced.len());
    let start = start_f * FRAME;
    let end = (end_f * FRAME).min(audio.len());

    // Normalise peak to ~0.9, at most 10x gain, so quiet voices are heard.
    let gain = (0.9 / peak).clamp(1.0, 10.0);
    let mut out: Vec<f32> = audio[start..end].iter().map(|v| v * gain).collect();

    // Whisper needs at least one second of audio; pad with silence.
    let min_len = TARGET_RATE as usize * 11 / 10;
    if out.len() < min_len {
        out.resize(min_len, 0.0);
    }

    // Find runs of silence inside the trimmed region.
    let mut pauses = Vec::new();
    let mut run_start: Option<usize> = None;
    for (i, v) in voiced[start_f..end_f].iter().enumerate() {
        match (v, run_start) {
            (false, None) => run_start = Some(i),
            (true, Some(s)) => {
                let ms = ((i - s) * FRAME_MS) as u32;
                if ms >= min_pause_ms {
                    pauses.push(((s * FRAME_MS) as u32, (i * FRAME_MS) as u32));
                }
                run_start = None;
            }
            _ => {}
        }
    }

    Prepared { audio: out, pauses, silent: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(ms: usize) -> Vec<f32> {
        (0..TARGET_RATE as usize * ms / 1000)
            .map(|i| ((i as f32) * 0.07).sin() * 0.3)
            .collect()
    }
    fn quiet(ms: usize) -> Vec<f32> {
        (0..TARGET_RATE as usize * ms / 1000)
            .map(|i| ((i as f32) * 1.3).sin() * 0.0005)
            .collect()
    }

    #[test]
    fn silent_recording_is_detected() {
        assert!(prepare(&quiet(2000), 1000).silent);
    }

    #[test]
    fn trims_and_finds_pauses() {
        let mut a = quiet(1000);
        a.extend(speech(1000));
        a.extend(quiet(1500));
        a.extend(speech(1000));
        a.extend(quiet(1000));
        let p = prepare(&a, 1000);
        assert!(!p.silent);
        // 1000 + 1500 + 1000 speech/pause + 2x250 padding
        let secs = p.audio.len() as f32 / TARGET_RATE as f32;
        assert!((3.8..4.2).contains(&secs), "trimmed length {secs}");
        assert_eq!(p.pauses.len(), 1);
        let (s, e) = p.pauses[0];
        assert!((1100..1400).contains(&s) && (2600..2900).contains(&e), "{s}-{e}");
    }
}

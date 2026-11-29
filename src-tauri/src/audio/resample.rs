//! Band-limited (windowed-sinc) resampling, good enough for speech recognition.

use std::f64::consts::PI;

const ZERO_CROSSINGS: f64 = 16.0;

pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = to as f64 / from as f64;
    // Low-pass a little below the lower of the two Nyquist frequencies.
    let cutoff = ratio.min(1.0) * 0.94;
    let half_width = ZERO_CROSSINGS / cutoff;
    let out_len = (input.len() as f64 * ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    let last = input.len() as isize - 1;

    for n in 0..out_len {
        let t = n as f64 / ratio;
        let start = (t - half_width).ceil() as isize;
        let end = (t + half_width).floor() as isize;
        let mut acc = 0.0f64;
        let mut wsum = 0.0f64;
        for k in start.max(0)..=end.min(last) {
            let x = t - k as f64;
            let w = cutoff * sinc(cutoff * x) * blackman(x / half_width);
            acc += input[k as usize] as f64 * w;
            wsum += w;
        }
        out.push(if wsum.abs() > 1e-9 { (acc / wsum) as f32 } else { 0.0 });
    }
    out
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// Blackman window over -1..1.
fn blackman(u: f64) -> f64 {
    if u.abs() >= 1.0 {
        0.0
    } else {
        0.42 + 0.5 * (PI * u).cos() + 0.08 * (2.0 * PI * u).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f64, rate: u32, secs: f64) -> Vec<f32> {
        (0..(rate as f64 * secs) as usize)
            .map(|i| (2.0 * PI * freq * i as f64 / rate as f64).sin() as f32 * 0.5)
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn keeps_length_ratio() {
        let out = resample(&vec![0.0; 48_000], 48_000, 16_000);
        assert_eq!(out.len(), 16_000);
        let out = resample(&vec![0.0; 44_100], 44_100, 16_000);
        assert_eq!(out.len(), 16_000);
    }

    #[test]
    fn passes_speech_band_and_removes_aliasing() {
        // 1 kHz should survive, 12 kHz (above the new 8 kHz Nyquist) should be removed.
        let speech = resample(&tone(1000.0, 48_000, 0.5), 48_000, 16_000);
        let alias = resample(&tone(12_000.0, 48_000, 0.5), 48_000, 16_000);
        let mid = 1000..7000;
        assert!(rms(&speech[mid.clone()]) > 0.3, "speech band lost");
        assert!(rms(&alias[mid]) < 0.02, "aliasing not removed");
    }
}

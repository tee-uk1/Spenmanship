//! Run a WAV file through the same pipeline as live dictation (minus insertion).
//!
//!   cargo run --example transcribe -- <model.bin | parakeet-folder> <audio.wav> [--email]

use spenmanship_lib::audio::{process, resample, TARGET_RATE};
use spenmanship_lib::cleanup::{self, CleanupOptions};
use spenmanship_lib::stt::{parakeet::ParakeetEngine, whisper::WhisperEngine, SpeechEngine, SttOptions};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (model, wav) = (&args[1], &args[2]);
    let email = args.iter().any(|a| a == "--email");

    let mut reader = hound::WavReader::open(wav)?;
    let spec = reader.spec();
    let ch = spec.channels as usize;
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => reader
            .samples::<i32>()
            .map(|s| s.unwrap() as f32 / (1i64 << (spec.bits_per_sample - 1)) as f32)
            .collect(),
        hound::SampleFormat::Float => reader.samples::<f32>().map(|s| s.unwrap()).collect(),
    };
    let mono: Vec<f32> = raw.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();

    let t0 = Instant::now();
    let audio = resample::resample(&mono, spec.sample_rate, TARGET_RATE);
    let prepared = process::prepare(&audio, 1200);
    println!("audio: {:.1}s, pauses: {:?}", audio.len() as f32 / TARGET_RATE as f32, prepared.pauses);

    let t_load = Instant::now();
    let engine: Box<dyn SpeechEngine> = if std::path::Path::new(model).is_dir() {
        Box::new(ParakeetEngine::load(model.as_ref())?)
    } else {
        println!("system: {}", whisper_rs::print_system_info());
        Box::new(WhisperEngine::load(model.as_ref(), model.contains(".en"))?)
    };
    println!("model load: {} ms", t_load.elapsed().as_millis());
    let _ = engine.transcribe(&vec![0.0; 16_000], &SttOptions::default());

    let t1 = Instant::now();
    let opts = SttOptions {
        language: Some("en".into()),
        prompt: Some("Hi Sam, thanks for the update. I've attached the notes from Tuesday's meeting.".into()),
        accurate: false,
    };
    let segs = engine.transcribe(&prepared.audio, &opts)?;
    let stt_ms = t1.elapsed().as_millis();
    for s in &segs {
        println!("  [{:>6}-{:>6}] {}", s.start_ms, s.end_ms, s.text);
    }
    let joined = cleanup::join_segments(&segs, &prepared.pauses, email);
    let text = cleanup::clean(&joined, CleanupOptions { remove_fillers: true, spoken_commands: true, email });
    println!("speech-to-text: {stt_ms} ms (excluding model load)");
    let _ = t0;
    println!("----- result -----\n{text}\n------------------");
    Ok(())
}
